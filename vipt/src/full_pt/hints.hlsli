// Hints: from where light comes to a place, learned from what the rays of the
// frames before found there. Most of the rays go by them, the others all around
// as ever, and each counts by how likely both together were to send it: the
// light is the same, but a small bright spot is no longer found by one ray in a
// hundred that is then worth a hundred. (Path guiding.) A hint is a table of 8 x
// 8 ways, all around the place, for a box of space and one of its six sides.
#define HINT_LEAST 48.0 // from so many finds on a hint is followed
#define NO_HINT 0xffffffffu
// What a hint has in its third word: how much it knows (half), what usually
// comes there (half, but its last 3 bits) and the side it is of; or, before it was
// ever worked out, only the side.
#define HINT_NEW 0xfffffff0u
float hintKnows(uint v) { return v >= HINT_NEW ? 0.0 : f16tof32(v & 65535u); }
float hintUsual(uint v) { return f16tof32(((v >> 16) & 0x1fffu) << 3); }
uint packKnows(float many, float usual, uint side) { return f32tof16(min(many, 60000.0)) | (f32tof16(clamp(usual, 1e-4, 60000.0)) >> 3) << 16 | side << 29; }
// What a hint keeps of that: its mean over many frames, and in one word that of
// the last few, only how bright, with of how many ways each of the two is.
uint cutLog(float v, float least, float steps, float top) { return uint(clamp((log2(max(v, 1e-30)) - least) * steps + 0.5, 0.0, top)); }
uint packCut(float soon, float ways, float waysSoon) { return cutLog(soon, -20.0, 128.0, 4095.0) | cutLog(ways, 0.0, 42.0, 1023.0) << 12 | cutLog(waysSoon, 0.0, 42.0, 1023.0) << 22; }
#define GLOSS_OF 16.0 // so many mirrored at once ("glossTeach"): as halves they end at 65504
float cutWays(uint v) { return ((v >> 12) & 1023u) ? exp2(float((v >> 12) & 1023u) / 42.0) : 0.0; }
float2 cutSoon(uint v) { return float2((v & 4095u) ? exp2(float(v & 4095u) / 128.0 - 20.0) : 0.0, v >> 22 ? exp2(float(v >> 22) / 42.0) : 0.0); }
float3 sideWay(uint side) { float s = side & 1u ? -1.0 : 1.0; return side < 2u ? float3(s, 0, 0) : side < 4u ? float3(0, s, 0) : float3(0, 0, s); }
uint3 hintKey(float3 at, float3 n, float size, uint level)
{
    int3 c = int3(floor((at + n * (0.13 * size)) / size));
    float3 a = abs(n);
    bool x = and(a.x > a.y, a.x > a.z), y = and(!x, a.y > a.z);
    uint side = select(x, 0u, select(y, 2u, 4u)) + select(select(x, n.x, select(y, n.y, n.z)) > 0.0, 0u, 1u);
    uint h = hash32(uint(c.x) ^ hash32(uint(c.y) ^ hash32(uint(c.z) ^ hash32((level | side << 4) + 0x2545f491u))));
    return uint3(hash32(h ^ (uint(c.x) * 0x9e3779b1u + uint(c.y) * 0x85ebca77u + uint(c.z) * 0xc2b2ae3du + side)) | 1u, h & (HINTS - 4u), side);
}
uint hintFind(uint3 k)
{
    [unroll] for (uint i = 0; i < 4u; i++) if (world.Load(OFF_HINT + (k.y + i) * 16u) == k.x) return k.y + i;
    return NO_HINT;
}
// The same for who makes none, with what it knows (its third word) in the same read: 0 if there is none.
uint hintSeek(float3 at, float3 n, float away, uint up, out float knows)
{
    uint level, found = NO_HINT, its = HINT_NEW;
    float size = 4.0 * cellSize(away, level) * float(1u << (3u * up));
    uint3 k = hintKey(at, n, size, level | up << 8), v[4];
    [unroll] for (uint i = 0; i < 4u; i++) v[i] = world.Load3(OFF_HINT + (k.y + i) * 16u);
    [unroll] for (uint j = 4u; j-- > 0u;) if (v[j].x == k.x) { found = k.y + j; its = v[j].z; }
    knows = hintKnows(its);
    return found;
}
// How many ways what a hint takes over from another counts for, at the most.
#ifndef HINT_HEIR
#define HINT_HEIR 4096.0
#endif
// And from a wide one: near enough for good.
#ifndef HINT_HEIR_WIDE
#define HINT_HEIR_WIDE 40000.0
#endif
// "up": 0 is the box itself; 1 and 2 are boxes 8 and 64 times as wide, taught by a
// few of the pixels. They know a place before the camera has turned to it, but not
// how open it is to the sky: a room and the street before it lie in the same one.
uint hintOf(float3 at, float3 n, float away, uint up, bool make)
{
    uint level;
    float size = 4.0 * cellSize(away, level) * float(1u << (3u * up));
    level |= up << 8;
    uint3 its_ = hintKey(at, n, size, level);
    uint key = its_.x, first = its_.y, side = its_.z, i;
    uint keys[4], used[4];
    [unroll] for (i = 0; i < 4u; i++) { uint2 v = world.Load2(OFF_HINT + (first + i) * 16u); keys[i] = v.x; used[i] = v.y; }
    [unroll] for (i = 0; i < 4u; i++) if (keys[i] == key) return first + i;
    if (!make) return NO_HINT;
    uint best = 4u, age = 8u;
    [unroll] for (i = 0; i < 4u; i++) { uint its = keys[i] == 0u ? 0xffffffffu : gTick - used[i]; if (its > age) { age = its; best = i; } }
    if (best == 4u) return NO_HINT;
    uint old, at_ = OFF_HINT + (first + best) * 16u;
    world.InterlockedCompareExchange(at_, keys[best], key, old);
    if (old == key) return first + best;
    if (old != keys[best]) return NO_HINT;
    // The boxes grow and shrink as the camera goes: what the one there until now knew
    // goes on. With none, what another place knew goes when it is next worked out.
    uint from = NO_HINT, to = first + best;
    uint2 knew = uint2(HINT_NEW | side, 0u);
    float heir = HINT_HEIR;
    [loop] for (uint t = 0; t < 4u; t++)
    {
        uint its = t == 0u ? hintFind(hintKey(at, n, size * 2.0, level + 1u))
            : t == 1u ? ((level & 255u) ? hintFind(hintKey(at, n, size * 0.5, level - 1u)) : NO_HINT)
            : up + t - 1u < 3u ? hintFind(hintKey(at, n, size * (t == 2u ? 8.0 : 64.0), level + ((t - 1u) << 8))) : NO_HINT;
        if (its == NO_HINT) continue;
        uint2 v = world.Load2(OFF_HINT + its * 16u + 8u);
        if (hintKnows(v.x) >= HINT_LEAST) { from = its; knew = v; heir = t < 2u ? HINT_HEIR : HINT_HEIR_WIDE; break; }
    }
    if (hintKnows(knew.x) >= HINT_LEAST)
    {
        [loop] for (uint j = 0; j < 32u; j++) world.Store4(OFF_HINT_WAY + to * 512u + j * 16u, world.Load4(OFF_HINT_WAY + from * 512u + j * 16u));
        uint4 cut = world.Load4(OFF_HINT_CUT + from * 32u + 16u);
        float2 soon = cutSoon(cut.w);
        world.Store4(OFF_HINT_CUT + to * 32u + 16u, uint4(cut.xyz, packCut(soon.x, min(cutWays(cut.w), heir), min(soon.y, 0.25 * HINT_HEIR))));
        world.Store2(OFF_HINT_KEPT + to * 8u, uint2(0u, world.Load(OFF_HINT_KEPT + from * 8u + 4u)));
    }
    else knew = uint2(HINT_NEW | side, 0u);
    uint3 gloss = knew.x < HINT_NEW ? world.Load3(OFF_HINT_GLOSS + from * 32u + 20u) : 0u;
    world.Store4(OFF_HINT_GLOSS + to * 32u, 0u);
    world.Store4(OFF_HINT_GLOSS + to * 32u + 16u, uint4(0u, gloss.xy, f32tof16(min(f16tof32(gloss.z), 0.25 * HINT_HEIR / GLOSS_OF))));
    bool same = knew.x < HINT_NEW && heir == HINT_HEIR && !up;
    world.Store3(at_ + 4u, uint3(gTick, knew.x, same ? knew.y & 0xff000000u : 0u));
    // Of rays that were counted for whoever had the place none counts here.
    world.Store2(OFF_HINT_UP + to * 8u, uint2(0u, same ? world.Load(OFF_HINT_UP + from * 8u + 4u) & (0xff000000u | HINT_UP_KNOWN) : 0u));
    world.Store(OFF_HINT_SKY + to * 4u, same ? world.Load(OFF_HINT_SKY + from * 4u) & HINT_OPENED : 0u);
    return to;
}
uint hintAt(float3 at, float3 n, float away, bool make) { return hintOf(at, n, away, 0u, make); }
// The boxes double in size 10, 20, 40 m away. On both sides of that some pixels go by the one size and
// some by the next, others in each frame: each size gives a wall a little more or less light, and a line
// across it went along with the camera. ("away" is how far a place is, not how deep in the picture: it
// stays what it is when the camera only turns, and the cells of the light cache ask by it too.)
#define HINT_BAND 0.5 // how wide that is, in doublings
float hintFar(float away, uint turn) { return away * exp2(HINT_BAND * (float(hash32(turn ^ 0x5bd1e995u) >> 8) / 16777216.0 - 0.5)); }
// The hint of a place, or of one beside it, if it knows enough; or that of all around.
uint hintNear(float3 p, float3 n, float away, uint turn)
{
    away = hintFar(away, turn);
    float3 t, k; frame(n, t, k);
    uint level;
    float2 u = (float2(turn & 65535u, turn >> 16) / 65536.0 - 0.5) * (4.0 * cellSize(away, level));
    float knows;
    uint hint = hintSeek(p + gCam.position + t * u.x + k * u.y, n, away, 0u, knows);
    if (hint == NO_HINT) hint = hintSeek(p + gCam.position, n, away, 0u, knows);
    if (knows >= HINT_LEAST) return hint;
    [loop] for (uint up = 1u; up < 3u; up++)
    {
        u *= 8.0;
        hint = hintSeek(p + gCam.position + t * u.x + k * u.y, n, away, up, knows);
        if (knows >= HINT_LEAST) return hint;
    }
    return NO_HINT;
}
uint hintBin(float3 d) { uint2 q = min(uint2(octEncode(d) * 8.0), 7u); return q.y * 8u + q.x; }
float3 hintWay(uint bin, float2 u) { return octDecode((float2(bin & 7u, bin >> 3) + u) / 8.0); }
// How much of a table's way lies before a surface.
float hintFaces(float3 way, float3 n) { return saturate((dot(way, n) + 0.2) / 1.2); }
// The same for a way that is a plain number where this is asked, so that nothing of it is worked out or read; "m": n / 1.2.
float hintFacing(uint bin, float3 m) { float3 w = hintWay(bin, 0.5); return saturate(mad(w.z, m.z, mad(w.y, m.y, mad(w.x, m.x, 0.2 / 1.2)))); }
// Which eight of the 64 ways a number lies in, by what they are worth up to the end of each eight ("rows"): the first
// of those ways. "left" becomes what is left of the number there.
uint hintRow(float rows[8], inout float left)
{
    uint b = 0u;
    float before = 0.0;
    [unroll] for (uint r = 0; r < 7u; r++) if (left >= rows[r]) { b = r * 8u + 8u; before = rows[r]; }
    left -= before;
    return b;
}
float hintTotal(uint packed) { return asfloat((packed & 0x3ffffu) << 13); }
// How likely the hint a pixel took was to send a ray that way.
float hintChance(uint packed, float3 d, float3 n)
{
    uint bin = hintBin(d);
    float its = asfloat(world.Load(OFF_HINT_WAY + (packed >> 18) * 512u + bin * 8u)) * hintFaces(hintWay(bin, 0.5), n), s = abs(d.x) + abs(d.y) + abs(d.z);
    return 16.0 * its / (hintTotal(packed) * s * s * s);
}
float sq(float x) { return x * x; }
// The mean of the squares is learned: a way is worth more rays the more what
// comes from there differs, not only the more there is.
void teach(uint hint, float3 d, float3 came)
{
    uint at = OFF_HINT_NEW + hint * 512u + hintBin(d) * 8u, old;
    world.InterlockedAdd(at, uint(min(sq(lum(came) * gCam.exposure / gLevel), 65000.0) * 8.0 + 0.5), old);
    world.InterlockedAdd(at + 4u, 1u, old);
}
// How much of the sky is seen from there, 0 to 1: indoors next to nothing.
float openThere(uint hint) { return float(world.Load(OFF_HINT + hint * 16u + 12u) >> 24) / 255.0; }
// The ways of a table that go up: those within some 50 degrees of the zenith.
bool goesUp(uint bin) { return hintWay(bin, 0.5).z > 0.7; }
// How much of a place is outdoors, 0 to 1. A big window lets in as much sky as a
// porch does, but there is a ceiling over the place: none of it comes from above.
// A place that sees much of the sky is outdoors whatever is over it.
float outThere(uint hint)
{
    float open_ = openThere(hint), some = smoothstep(0.03, 0.12, open_);
    if (!KNOW_ROOMS) return some;
    uint up = world.Load(OFF_HINT_UP + hint * 8u + 4u);
    return up & HINT_UP_KNOWN ? some * max(smoothstep(0.05, 0.3, float(up >> 24) / 255.0), smoothstep(0.3, 0.5, open_)) : 0.0;
}
// The light that was cut from what pixels found, for all the pixels around;
// "ways": of how many, those that led nowhere too, or it would be too much.
// "kept": what the bound left.
void teachCut(uint hint, float3 cut, float3 kept, uint ways)
{
    uint at = OFF_HINT_CUT + hint * 32u, old;
    uint3 v = uint3(clamp(cut * gCam.exposure / gLevel, 0.0, 2000.0) * 64.0 + 0.5);
    if (v.x) world.InterlockedAdd(at, v.x, old);
    if (v.y) world.InterlockedAdd(at + 4u, v.y, old);
    if (v.z) world.InterlockedAdd(at + 8u, v.z, old);
    world.InterlockedAdd(at + 12u, ways, old);
    world.InterlockedAdd(OFF_HINT_KEPT + hint * 8u, uint(clamp(lum(kept) * gCam.exposure / gLevel, 0.0, 2000.0) * 64.0 + 0.5), old);
}
// (false: not known yet, and nothing is to be cut there)
bool cutKnown(uint hint, out float3 back)
{
    uint4 v = world.Load4(OFF_HINT_CUT + hint * 32u + 16u);
    bool known = cutWays(v.w) > CUT_LEAST && all(isfinite(asfloat(v.xyz)));
    back = known ? asfloat(v.xyz) * (gLevel / max(gCam.exposure, 1e-20)) : 0.0;
    return known;
}
// How much of it a pixel is given that has found so much by itself ("lit"). What is cut comes from where the rest
// does: a pixel that finds little, behind a sleeve or under a shelf, is given little, and one that found nothing in
// this frame nothing. (As much for all of the box it was too bright there; and laid evenly under a little noise it
// was no noise any more to Ray Reconstruction, that drew it as fine dark squiggles.) Where much more is cut than is
// left, of a few small bright things, that would be all noise: most of it is for all then.
float cutPart(uint hint, float3 back, float3 lit)
{
    float kept = asfloat(world.Load(OFF_HINT_KEPT + hint * 8u + 4u)) * (gLevel / max(gCam.exposure, 1e-20)), cut = lum(back);
    return kept > 0.0 && isfinite(kept) ? lerp(1.0, min(lum(lit) / kept, 8.0), min(1.0, 2.0 * kept / (kept + cut))) : 1.0;
}
// The same for what is mirrored where a surface is too smooth for one ray to do for both, and too rough for its
// own to meet the same thing twice: wet stones at night. Of some hundred pixels one has its ray on the bright
// spot a lamp makes on the wall it hangs from, and Ray Reconstruction draws that one as a pale patch.
#define GLOSS_BOUND 8.0
float glossy(float rough) { return smoothstep(0.15, 0.35, rough); }
// (rgb: what was cut; w: what was left. False: not known yet.)
bool glossKnown(uint hint, out float4 was)
{
    uint3 v = world.Load3(OFF_HINT_GLOSS + hint * 32u + 20u);
    was = f16tof32(uint4(v.x & 65535u, v.x >> 16, v.y & 65535u, v.y >> 16)) * (gLevel / max(gCam.exposure, 1e-20));
    return f16tof32(v.z) * GLOSS_OF > CUT_LEAST && all(isfinite(was));
}
void glossTeach(uint hint, float3 cut, float3 kept, float part)
{
    uint at = OFF_HINT_GLOSS + hint * 32u, old;
    uint4 v = uint4(clamp(float4(cut, lum(kept) * part) * (gCam.exposure / gLevel), 0.0, 2000.0) * 64.0 + 0.5);
    if (v.x) world.InterlockedAdd(at, v.x, old);
    if (v.y) world.InterlockedAdd(at + 4u, v.y, old);
    if (v.z) world.InterlockedAdd(at + 8u, v.z, old);
    if (v.w) world.InterlockedAdd(at + 12u, v.w, old);
    world.InterlockedAdd(at + 16u, uint(part * 16.0 + 0.5), old);
}
// Once a frame: what was found goes into the tables.
// What takes all 64 ways is added up in each wave, then from wave to wave, however many lanes those have: a place for
// each wave, in the order they come.
groupshared float4 gsTold[64]; // what came by how well it is known; that, 1 a way at most; how often; how much of its ways lies before the hint's side
groupshared uint2 gsCame[64]; // rays, those of them that went up
groupshared float gsWorth[64];
groupshared uint gsWaves[2];
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void hints(uint3 group : SV_GroupID, uint lane : SV_GroupIndex)
{
    gTick = world.Load(0);
    uint hint = group.y * 256u + group.x, at = OFF_HINT_WAY + hint * 512u + lane * 8u, new_ = OFF_HINT_NEW + hint * 512u + lane * 8u;
    uint4 head = world.Load4(OFF_HINT + hint * 16u);
    bool now = head.x != 0u && gTick - head.y <= 1u;
    if (!now) return; // (all of a group alike: none waits for the others then)
    // What was kept and what the last frame found are in its steps: in today's from here on ("settings").
    float step_ = asfloat(world.Load(120));
    if (!(step_ > 0.0)) step_ = 1.0;
    uint2 found = world.Load2(new_);
    float2 had = head.z >= HINT_NEW ? 0.0 : float2(f16tof32(world.Load(at + 4u)), f16tof32(world.Load(at + 4u) >> 16));
    had.y = min(had.y, 512.0) * HINT_KEEP;
    float many = had.y + float(found.y), mean = many > 0.0 ? (had.x * had.y + float(found.x) / 8.0) / many * (step_ * step_) : 0.0;
    if (!isfinite(mean)) { mean = 0.0; many = 0.0; }
    uint side = head.z >= HINT_NEW ? head.z & 7u : head.z >> 29, slot;
    float faces = hintFaces(hintWay(lane, 0.5), sideWay(side));
    float4 told_ = WaveActiveSum(float4(mean * min(many, 1.0), min(many, 1.0), many, faces));
    uint2 came_ = WaveActiveSum(uint2(found.y, goesUp(lane) ? found.y : 0u));
    if (lane == 0u) gsWaves[0] = gsWaves[1] = 0u;
    world.Store2(new_, 0u);
    world.Store(at + 4u, f32tof16(min(mean, 60000.0)) | f32tof16(min(many, 60000.0)) << 16);
    GroupMemoryBarrierWithGroupSync();
    if (WaveIsFirstLane()) { InterlockedAdd(gsWaves[0], 1u, slot); gsTold[slot] = told_; gsCame[slot] = came_; }
    GroupMemoryBarrierWithGroupSync();
    float2 all_ = 0.0;
    [loop] for (uint i = 0; i < gsWaves[0]; i++) all_ += gsTold[i].xy;
    // Of ways that nothing is known of: what is usual here.
    float usual = all_.x / max(all_.y, 1e-3), worth = sqrt(max((mean * many + usual) / (many + 1.0), 0.0004 * usual));
    world.Store(at, asuint(worth + 1e-9));
    float worth_ = WaveActiveSum(faces * worth);
    if (WaveIsFirstLane()) { InterlockedAdd(gsWaves[1], 1u, slot); gsWorth[slot] = worth_; }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u)
    {
        // All that comes to a surface of its side, by what the ways before it are
        // worth: the bound on a ray there ("settle") goes by it.
        told_ = 0.0; came_ = 0u; worth_ = 0.0;
        [loop] for (uint j = 0; j < gsWaves[0]; j++) { told_ += gsTold[j]; came_ += gsCame[j]; worth_ += gsWorth[j]; }
        uint came = came_.x, rose = came_.y;
        world.Store(OFF_HINT + hint * 16u + 8u, packKnows(told_.z, worth_ / max(told_.w, 1e-3), side));
        uint cutAt = OFF_HINT_CUT + hint * 32u;
        uint4 cut = world.Load4(cutAt), kept = head.z >= HINT_NEW ? 0u : world.Load4(cutAt + 16u);
        if (!all(isfinite(asfloat(kept.xyz)))) kept = 0u;
        float3 back = asfloat(kept.xyz) * step_, told = float3(cut.xyz) * (step_ / 64.0);
        float ways = float(cut.w), of_ = cutWays(kept.w);
        float2 soon = cutSoon(kept.w) * float2(step_, 1.0);
        // Lamps that go on or off (992: how much changed just now): it is found
        // anew then, what is known at once much less.
        float changed = asfloat(world.Load(992));
        float anew = changed >= 0.0 ? saturate(2.0 * changed) : 0.0;
        of_ = min(of_, 1e6) * lerp(CUT_KEEP, 0.02, anew); soon.y = min(soon.y, 1e6) * lerp(CUT_SOON, 0.02, anew);
        uint2 stays = world.Load2(OFF_HINT_KEPT + hint * 8u);
        float stay = head.z >= HINT_NEW || !isfinite(asfloat(stays.y)) ? 0.0 : asfloat(stays.y) * step_;
        // One find a thousand times as bright as the rest lit up all of its box at once, a pale patch for a frame:
        // it goes in a little a frame, by what light there is, and what is left waits for the next ones.
        float3 waits = 0.0;
        if (anew <= 0.0 && of_ > 0.0 && any(told > 0.0))
        {
            float most = CUT_RISE * (of_ + ways) * (stay + lum(back) + 0.01), share = min(most / max(lum(told), 1e-20), 1.0);
            waits = told * ((1.0 - share) * min(30.0 * most / max(lum(told), 1e-20), 1.0)); told *= share;
        }
        back = of_ + ways > 0.0 ? (back * of_ + told) / (of_ + ways) : 0.0;
        world.Store2(OFF_HINT_KEPT + hint * 8u, uint2(0u, asuint(of_ + ways > 0.0 ? (stay * of_ + float(stays.x) * (step_ / 64.0)) / (of_ + ways) : 0.0)));
        soon.x = soon.y + ways > 0.0 ? (soon.x * soon.y + lum(told)) / (soon.y + ways) : 0.0;
        of_ += ways; soon.y += ways;
        // Such rays are few, and what a few frames say of them comes and goes: a
        // whole wall was seen to breathe with it. So the long mean counts, unless
        // the last frames are far from it: then the light did change, and it follows.
        float l = lum(back), held = clamp(l, soon.x / CUT_STRAY, soon.x * CUT_STRAY);
        if (held != l) { back *= l > 0.0 ? held / l : 0.0; of_ = min(of_, 2.0 * soon.y); }
        // Over as many frames as it takes, the rays and those that got to the sky alike.
        uint sky = world.Load(OFF_HINT + hint * 16u + 12u), was = sky >> 24, ago = world.Load(OFF_HINT_SKY + hint * 4u);
        came += ago & ~HINT_OPENED;
        if (came >= HINT_OPEN)
        {
            uint now_ = uint(saturate(float(sky & 0xffffffu) / float(came)) * 255.0 + 0.5);
            was = !(ago & HINT_OPENED) ? now_ : was < now_ ? was + max((now_ - was) / 16u, 1u) : was > now_ ? was - max((was - now_) / 16u, 1u) : was;
            world.Store(OFF_HINT + hint * 16u + 12u, was << 24);
            ago = HINT_OPENED; came = 0u;
        }
        world.Store(OFF_HINT_SKY + hint * 4u, (ago & HINT_OPENED) | came);
        // The same for those that went up. What looks down sends none: how open it
        // is says all of it.
        uint2 up_ = world.Load2(OFF_HINT_UP + hint * 8u);
        rose += up_.y & 0xffffu;
        if (side == 5u) world.Store2(OFF_HINT_UP + hint * 8u, uint2(0u, 0xff000000u | HINT_UP_KNOWN));
        else if (rose >= HINT_UP_LEAST)
        {
            uint now_ = uint(saturate(float(up_.x) / float(rose)) * 255.0 + 0.5), had_ = up_.y >> 24;
            had_ = !(up_.y & HINT_UP_KNOWN) ? now_ : had_ < now_ ? had_ + max((now_ - had_) / 16u, 1u) : had_ > now_ ? had_ - max((had_ - now_) / 16u, 1u) : had_;
            world.Store2(OFF_HINT_UP + hint * 8u, uint2(0u, had_ << 24 | HINT_UP_KNOWN));
        }
        else world.Store(OFF_HINT_UP + hint * 8u + 4u, (up_.y & 0xffff0000u) | rose);
        uint glossAt = OFF_HINT_GLOSS + hint * 32u;
        uint4 shone = world.Load4(glossAt);
        uint3 shine_ = head.z >= HINT_NEW ? 0u : world.Load3(glossAt + 20u);
        float4 had_gloss = f16tof32(uint4(shine_.x & 65535u, shine_.x >> 16, shine_.y & 65535u, shine_.y >> 16)) * step_;
        float glossOf = f16tof32(shine_.z) * GLOSS_OF * lerp(CUT_KEEP, 0.02, anew), glossWays = float(world.Load(glossAt + 16u)) / 16.0;
        if (!all(isfinite(had_gloss)) || !isfinite(glossOf)) { had_gloss = 0.0; glossOf = 0.0; }
        if (glossOf + glossWays > 0.0) had_gloss = (had_gloss * glossOf + float4(shone) * (step_ / 64.0)) / (glossOf + glossWays);
        uint4 halves = f32tof16(min(had_gloss, 60000.0));
        world.Store4(glossAt, 0u);
        world.Store4(glossAt + 16u, uint4(0u, halves.x | halves.y << 16, halves.z | halves.w << 16, f32tof16(min((glossOf + glossWays) / GLOSS_OF, 60000.0))));
        world.Store4(cutAt, uint4(uint3(min(waits * 64.0, 4e8)), 0u));
        world.Store4(cutAt + 16u, uint4(asuint(back), packCut(soon.x, of_, soon.y)));
    }
}
