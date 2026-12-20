use crate::render::gpu::{GpuRenderer, ParticleVert, MAX_DRAWS, MAX_PARTICLES};
use crate::render::scene::{FrameScene, MaterialKind};
use glam::Vec3;

impl GpuRenderer {
    pub fn render_frame(&mut self, scene: &FrameScene, cam_right: Vec3, cam_up: Vec3) -> Result<(), String> {
        let surface_tex = match self.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(e) => return Err(format!("surface error: {e}")),
        };
        let swap_view = surface_tex.texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Upload frame uniforms
        self.queue.write_buffer(&self.frame_ubo, 0, bytemuck::bytes_of(&scene.frame));

        // Pack object uniforms into dynamic offset buffer
        let draw_count = scene.draws.len().min(MAX_DRAWS);
        let stride = self.obj_stride as usize;
        let mut obj_bytes = vec![0u8; draw_count.max(1) * stride];
        for (i, d) in scene.draws.iter().take(draw_count).enumerate() {
            let src = bytemuck::bytes_of(&d.uniforms);
            let dst = &mut obj_bytes[i * stride..i * stride + src.len()];
            dst.copy_from_slice(src);
        }
        self.queue.write_buffer(&self.obj_ubo, 0, &obj_bytes);

        // Build billboarded particle quads
        let p_count = scene.particles.len().min(MAX_PARTICLES);
        let mut p_verts = Vec::with_capacity(p_count * 6);
        for p in scene.particles.iter().take(p_count) {
            let c = Vec3::new(p.pos_size[0], p.pos_size[1], p.pos_size[2]);
            let hs = p.pos_size[3] * 0.5;
            let r = cam_right * hs;
            let u = cam_up * hs;
            let p0 = (c - r - u).to_array();
            let p1 = (c + r - u).to_array();
            let p2 = (c + r + u).to_array();
            let p3 = (c - r + u).to_array();
            let col = p.color_alpha;
            p_verts.push(ParticleVert { pos: p0, uv: [0.0, 1.0], color: col });
            p_verts.push(ParticleVert { pos: p1, uv: [1.0, 1.0], color: col });
            p_verts.push(ParticleVert { pos: p2, uv: [1.0, 0.0], color: col });
            p_verts.push(ParticleVert { pos: p0, uv: [0.0, 1.0], color: col });
            p_verts.push(ParticleVert { pos: p2, uv: [1.0, 0.0], color: col });
            p_verts.push(ParticleVert { pos: p3, uv: [0.0, 0.0], color: col });
        }
        if !p_verts.is_empty() {
            self.queue.write_buffer(&self.particle_vb, 0, bytemuck::cast_slice(&p_verts));
        }

        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("tdf_frame"),
        });

        // Pass 1: Directional Shadow Map
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.shadow_pipe);
            rp.set_bind_group(0, &self.backdrop_bg, &[]);
            for (i, d) in scene.draws.iter().take(draw_count).enumerate() {
                if !d.cast_shadow {
                    continue;
                }
                if let Some(m) = self.meshes.get(&d.mesh) {
                    if m.index_count == 0 {
                        continue;
                    }
                    rp.set_bind_group(1, &self.obj_bg, &[(i * stride) as u32]);
                    rp.set_vertex_buffer(0, m.vb.slice(..));
                    rp.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..m.index_count, 0, 0..1);
                }
            }
        }

        // Pass 2: HDR Scene (backdrop + opaque PBR + translucent PBR + additive particles)
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_scene_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Backdrop gradient
            rp.set_pipeline(&self.backdrop_pipe);
            rp.set_bind_group(0, &self.backdrop_bg, &[]);
            rp.draw(0..3, 0..1);

            // Opaque PBR meshes
            rp.set_pipeline(&self.pbr_opaque_pipe);
            rp.set_bind_group(0, &self.frame_bg, &[]);
            for (i, d) in scene.draws.iter().take(draw_count).enumerate() {
                if d.pass != MaterialKind::Opaque {
                    continue;
                }
                self.draw_pbr_item(&mut rp, d, (i * stride) as u32);
            }

            // Translucent PBR meshes (acrylic upper deck, ramps, slingshots, glowing inserts, glass sheen)
            rp.set_pipeline(&self.pbr_trans_pipe);
            rp.set_bind_group(0, &self.frame_bg, &[]);
            for (i, d) in scene.draws.iter().take(draw_count).enumerate() {
                if d.pass != MaterialKind::Translucent {
                    continue;
                }
                self.draw_pbr_item(&mut rp, d, (i * stride) as u32);
            }

            // Particles
            if !p_verts.is_empty() {
                rp.set_pipeline(&self.particle_pipe);
                rp.set_bind_group(0, &self.backdrop_bg, &[]);
                rp.set_vertex_buffer(0, self.particle_vb.slice(..));
                rp.draw(0..p_verts.len() as u32, 0..1);
            }
        }

        // Pass 3: Bloom Bright-pass (HDR -> bloom A)
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom_bright"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.bloom_a_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.bright_pipe);
            rp.set_bind_group(0, &self.bright_bg, &[]);
            rp.draw(0..3, 0..1);
        }

        // Passes 4-7: Separable Gaussian Blur (2 iterations H <-> V)
        for pass in 0..2 {
            let (bg_h, bg_v) = if pass == 0 {
                (&self.blur_h_bg, &self.blur_v_bg)
            } else {
                (&self.blur_h2_bg, &self.blur_v2_bg)
            };
            {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_h"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_b_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_pipeline(&self.blur_pipe);
                rp.set_bind_group(0, bg_h, &[]);
                rp.draw(0..3, 0..1);
            }
            {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_v"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_pipeline(&self.blur_pipe);
                rp.set_bind_group(0, bg_v, &[]);
                rp.draw(0..3, 0..1);
            }
        }

        // Pass 8: Composite (HDR + bloom -> ACES Filmic -> swapchain)
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&self.composite_pipe);
            rp.set_bind_group(0, &self.composite_bg, &[]);
            rp.draw(0..3, 0..1);
        }

        self.queue.submit(Some(enc.finish()));
        surface_tex.present();
        Ok(())
    }

    fn draw_pbr_item<'a>(&'a self, rp: &mut wgpu::RenderPass<'a>, d: &crate::render::scene::DrawCmd, offset: u32) {
        let Some(m) = self.meshes.get(&d.mesh) else { return };
        if m.index_count == 0 {
            return;
        }
        let tex_mode = d.uniforms.flags[0];
        let mat_bg = if tex_mode > 3.5 {
            self.mat_cabinet.as_ref().unwrap_or(&self.mat_const)
        } else if tex_mode > 2.5 {
            self.mat_props.as_ref().unwrap_or(&self.mat_const)
        } else if tex_mode > 1.5 {
            self.mat_upper.as_ref().unwrap_or(&self.mat_const)
        } else if tex_mode > 0.5 {
            self.mat_lower.as_ref().unwrap_or(&self.mat_const)
        } else {
            &self.mat_const
        };
        rp.set_bind_group(1, &self.obj_bg, &[offset]);
        rp.set_bind_group(2, &mat_bg.bind_group, &[]);
        rp.set_vertex_buffer(0, m.vb.slice(..));
        rp.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..m.index_count, 0, 0..1);
    }
}
