// WGSL tells only an entry point which thread it is.

export uint before() { return WaveGetLaneIndex(); }
export uint all() { return WaveGetLaneCount() + before(); }
export uint sum(uint x) { return WaveActiveSum(x); }
