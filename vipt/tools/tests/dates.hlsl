// For the test "an_old_date_does_not_stand" (src/full_pt.rs): the light cache's own code, asked for the same places at
// one count of frames and then at another. "tick": the frame's number.
#include "../../src/full_pt/path.hlsl"
cbuffer Asked : register(b0, space9) { uint tick, places; };
RWByteAddressBuffer told : register(u0, space9);
[numthreads(1, 1, 1)]
void ask()
{
    world.Store(0, tick);
    world.Store4(OFF_CACHE, uint4(0u, 0u, 0u, 0u));
    gTick = tick;
    for (uint i = 0u; i < places; i++) lightOn(float3(float(i) * 0.9, 1.0, 2.0), float3(0.0, 0.0, 1.0), 0.125, 0u);
}
// How many are in use, as "cellsFind" counted them, and how many of them get new light.
[numthreads(1, 1, 1)]
void answer() { told.Store2(0, uint2(world.Load(OFF_CACHE + 4u), world.Load(OFF_CACHE))); }
