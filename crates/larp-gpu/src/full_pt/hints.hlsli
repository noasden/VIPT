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
float3 sideWay(uint side) { float s = side & 1u ? -1.0 : 1.0; return side < 2u ? float3(s, 0, 0) : side < 4u ? float3(0, s, 0) : float3(0, 0, s); }
uint hintAt(float3 at, float3 n, float away, bool make)
{
    uint level;
    float size = 4.0 * cellSize(away, level);
    int3 c = int3(floor((at + n * (0.13 * size)) / size));
    float3 a = abs(n);
    uint side = a.x > a.y && a.x > a.z ? (n.x > 0.0 ? 0u : 1u) : a.y > a.z ? (n.y > 0.0 ? 2u : 3u) : n.z > 0.0 ? 4u : 5u;
    uint h = hash32(uint(c.x) ^ hash32(uint(c.y) ^ hash32(uint(c.z) ^ hash32((level | side << 4) + 0x2545f491u))));
    uint key = hash32(h ^ (uint(c.x) * 0x9e3779b1u + uint(c.y) * 0x85ebca77u + uint(c.z) * 0xc2b2ae3du + side)) | 1u, first = h & (HINTS - 4u), i;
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
    // What another place knew goes when it is next worked out.
    world.Store3(at_ + 4u, uint3(gTick, HINT_NEW | side, 0u));
    return first + best;
}
// The hint of a place, or of one beside it, if it knows enough.
uint hintNear(float3 p, float3 n, float away, uint turn)
{
    float3 t, k; frame(n, t, k);
    uint level;
    float2 u = (float2(turn & 65535u, turn >> 16) / 65536.0 - 0.5) * (4.0 * cellSize(away, level));
    uint hint = hintAt(p + gCam.position + t * u.x + k * u.y, n, away, false);
    if (hint == NO_HINT) hint = hintAt(p + gCam.position, n, away, false);
    return hint != NO_HINT && hintKnows(world.Load(OFF_HINT + hint * 16u + 8u)) >= HINT_LEAST ? hint : NO_HINT;
}
uint hintBin(float3 d) { uint2 q = min(uint2(octEncode(d) * 8.0), 7u); return q.y * 8u + q.x; }
float3 hintWay(uint bin, float2 u) { return octDecode((float2(bin & 7u, bin >> 3) + u) / 8.0); }
// How much of a table's way lies before a surface.
float hintFaces(float3 way, float3 n) { return saturate((dot(way, n) + 0.2) / 1.2); }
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
// The light that was cut from what pixels found, for all the pixels around;
// "ways": of how many, those that led nowhere too, or it would be too much.
void teachCut(uint hint, float3 cut, uint ways)
{
    uint at = OFF_HINT_CUT + hint * 32u, old;
    uint3 v = uint3(clamp(cut * gCam.exposure / gLevel, 0.0, 2000.0) * 64.0 + 0.5);
    if (v.x) world.InterlockedAdd(at, v.x, old);
    if (v.y) world.InterlockedAdd(at + 4u, v.y, old);
    if (v.z) world.InterlockedAdd(at + 8u, v.z, old);
    world.InterlockedAdd(at + 12u, ways, old);
}
// (false: not known yet, and nothing is to be cut there)
bool cutKnown(uint hint, out float3 back)
{
    float4 v = asfloat(world.Load4(OFF_HINT_CUT + hint * 32u + 16u));
    bool known = v.w > CUT_LEAST && all(isfinite(v.xyz));
    back = known ? v.xyz * (gLevel / max(gCam.exposure, 1e-20)) : 0.0;
    return known;
}
// Once a frame: what was found goes into the tables.
groupshared float2 gsTold[64];
groupshared uint gsCame[64];
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void hints(uint3 group : SV_GroupID, uint lane : SV_GroupIndex)
{
    gTick = world.Load(0);
    uint hint = group.y * 256u + group.x, at = OFF_HINT_WAY + hint * 512u + lane * 8u, new_ = OFF_HINT_NEW + hint * 512u + lane * 8u;
    uint4 head = world.Load4(OFF_HINT + hint * 16u);
    bool now = head.x != 0u && gTick - head.y <= 1u;
    gsCame[lane] = 0u;
    if (now)
    {
        uint2 found = world.Load2(new_);
        gsCame[lane] = found.y;
        float2 had = head.z >= HINT_NEW ? 0.0 : float2(f16tof32(world.Load(at + 4u)), f16tof32(world.Load(at + 4u) >> 16));
        had.y = min(had.y, 512.0) * HINT_KEEP;
        float many = had.y + float(found.y), mean = many > 0.0 ? (had.x * had.y + float(found.x) / 8.0) / many : 0.0;
        if (!isfinite(mean)) { mean = 0.0; many = 0.0; }
        gsTold[lane] = float2(mean, many);
        world.Store2(new_, 0u);
        world.Store(at + 4u, f32tof16(min(mean, 60000.0)) | f32tof16(min(many, 60000.0)) << 16);
    }
    else gsTold[lane] = 0.0;
    GroupMemoryBarrierWithGroupSync();
    if (!now) return;
    float2 all_ = 0.0;
    [loop] for (uint i = 0; i < 64u; i++) all_ += float2(gsTold[i].x * min(gsTold[i].y, 1.0), min(gsTold[i].y, 1.0));
    float usual = all_.x / max(all_.y, 1e-3);
    // Of ways that nothing is known of: what is usual here.
    world.Store(at, asuint(sqrt(max((gsTold[lane].x * gsTold[lane].y + usual) / (gsTold[lane].y + 1.0), 0.0004 * usual)) + 1e-9));
    if (lane == 0u)
    {
        // All that comes to a surface of its side, by what the ways before it are
        // worth: the bound on a ray there ("settle") goes by it.
        float many = 0.0, worth_ = 0.0, faces_ = 0.0;
        uint side = head.z >= HINT_NEW ? head.z & 7u : head.z >> 29, came = 0u;
        float3 up = sideWay(side);
        [loop] for (uint j = 0; j < 64u; j++)
        {
            float f = hintFaces(hintWay(j, 0.5), up);
            many += gsTold[j].y; came += gsCame[j]; faces_ += f;
            worth_ += f * sqrt(max((gsTold[j].x * gsTold[j].y + usual) / (gsTold[j].y + 1.0), 0.0004 * usual));
        }
        world.Store(OFF_HINT + hint * 16u + 8u, packKnows(many, worth_ / max(faces_, 1e-3), side));
        uint cutAt = OFF_HINT_CUT + hint * 32u;
        uint4 cut = world.Load4(cutAt);
        float4 before = head.z >= HINT_NEW ? 0.0 : asfloat(world.Load4(cutAt + 16u));
        if (!all(isfinite(before))) before = 0.0;
        // Lamps that go on or off (992: how much changed just now): it is found
        // anew then, what is known at once much less.
        float changed = asfloat(world.Load(992));
        before.w = min(before.w, 1e6) * lerp(CUT_KEEP, 0.02, changed >= 0.0 ? saturate(2.0 * changed) : 0.0);
        float all__ = before.w + float(cut.w);
        uint sky = world.Load(OFF_HINT + hint * 16u + 12u), was = sky >> 24;
        if (came > 32u)
        {
            uint now_ = uint(saturate(float(sky & 0xffffffu) / float(came)) * 255.0 + 0.5);
            was = head.z >= HINT_NEW ? now_ : was < now_ ? was + max((now_ - was) / 16u, 1u) : was > now_ ? was - max((was - now_) / 16u, 1u) : was;
            world.Store(OFF_HINT + hint * 16u + 12u, was << 24);
        }
        world.Store4(cutAt, 0u);
        world.Store4(cutAt + 16u, asuint(all__ > 0.0 ? float4((before.xyz * before.w + float3(cut.xyz) / 64.0) / all__, all__) : 0.0));
    }
}
