const PREFIX = 'tdf-v1-';

export const storage = {
  get(key, fallback = null) {
    try {
      const raw = localStorage.getItem(PREFIX + key);
      return raw === null ? fallback : JSON.parse(raw);
    } catch (_) {
      return fallback;
    }
  },
  set(key, val) {
    try {
      localStorage.setItem(PREFIX + key, JSON.stringify(val));
    } catch (_) {}
  },
  getScores(slug) {
    const list = this.get('scores-' + slug, null);
    if (Array.isArray(list) && list.length > 0) return list.slice(0, 5);
    return [
      { initials: 'KNY', score: 750000 },
      { initials: 'NBL', score: 500000 },
      { initials: 'TDF', score: 300000 },
      { initials: 'ACE', score: 180000 },
      { initials: 'PIN', score: 100000 },
    ];
  },
  saveScore(slug, initials, score) {
    const list = this.getScores(slug);
    list.push({ initials: initials.toUpperCase().slice(0, 3) || 'ACE', score: Number(score) || 0 });
    list.sort((a, b) => b.score - a.score);
    const trimmed = list.slice(0, 5);
    this.set('scores-' + slug, trimmed);
    return trimmed;
  },
};
