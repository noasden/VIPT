"""registers.py read <passes folder> <host's cache/shaders folder> <out.json> [<host's shader-replace folder>]
registers.py table <registers.txt> <ours.json> [<another build's json>...]

What each register of the host's translation of a pass stands for in the title's own program.

`passes` is what the mod writes with a folder `mods/VIPT/passes`: the program and the root signature of each
pass. The host keeps, behind each program in its cache, the map it made: which entry of which of the title's
tables lies in which register. The title's program is the same in every build, so the entry is the same too,
and the registers of two builds are matched through it."""
import json, os, struct, sys
from concurrent.futures import ThreadPoolExecutor

ROOTS = {0: 'constants', 1: 'descriptor', 2: 'table', 3: 'sampler', 4: 'heap', 5: 'samplers'}


class Reader:
    def __init__(self, b): self.b, self.p = b, 0
    def word(self):
        v = struct.unpack_from('<I', self.b, self.p)[0]; self.p += 4
        return v
    def words(self, n): return [self.word() for _ in range(n)]
    def rows(self, n): return [self.words(n) for _ in range(self.word())]
    def bytes(self):
        n = self.word(); self.p += n
        return list(self.b[self.p - n:self.p])


def body(b):
    """`VSH5`: the shader cache's file, as `encode_body` of the host writes it."""
    r = Reader(b[:-32]); assert r.b[:4] == b'VSH5', r.b[:4]
    r.p = 4; stage = r.word(); n = r.word(); r.p += n
    user = [(i, s, ROOTS.get(k, k), d) for i, s, k, d in r.rows(4)]
    r.rows(4); statics = r.rows(10)
    cbvs, srvs, uavs = r.bytes(), r.bytes(), r.bytes()
    r.rows(5); r.rows(2); r.words(3); r.rows(4); r.rows(2)
    m = {'stage': stage, 'user': user, 'statics': statics, 'cbvs': cbvs, 'srvs': srvs, 'uavs': uavs}
    m['b'] = r.rows(3)          # register, title's table, entry
    m['t'] = r.rows(4)          # the same, and at most how many bytes: root views (space 1)
    m['T'] = r.rows(4)          # the same, and the shape: views in tables (space 2)
    m['bundle'] = r.word()
    m['s'] = r.rows(4)
    m['U'] = r.rows(4)
    m['shifts'] = r.words(2)
    assert r.p == len(r.b), (r.p, len(r.b))
    return m


def beside(folder, h):
    """The map of a program that the host replaces by one of its own: text files beside it."""
    def rows(x):
        f = os.path.join(folder, f'{h}.compute.{x}')
        lines = open(f, encoding='utf-8').read().splitlines() if os.path.exists(f) else []
        return [l.split('#')[0].split() for l in lines if l.split('#')[0].strip()]
    m = {'stage': None, 'user': [], 'statics': [], 's': [], 'replaced': True}
    for k, x, n in (('b', 'cbvs', 3), ('t', 'srvs', 4), ('T', 'tsrvs', 3), ('U', 'tuavs', 3)):
        m[k] = [[int(v) for v in r[:n]] for r in rows(x) if r[0].isdigit()]
    m['shift'] = [r for x in ('srvs', 'tsrvs') for r in rows(x) if r[0] == 'shift']
    m['views'] = rows('views')
    return m


def layout(d):
    """As `names::layout`: the root signature as a number."""
    n = struct.unpack_from('<I', d, 28)[0]
    for o in struct.unpack_from('<%dI' % n, d, 32):
        if d[o:o + 4] == b'RTS0': c = d[o + 8:]; break
    version, count, at = struct.unpack_from('<3I', c)
    size, words, shown = (24 if version == 2 else 20), [], []
    for i in range(count):
        kind, _, o = struct.unpack_from('<3I', c, at + 12 * i)
        if kind == 0:
            nr, ro = struct.unpack_from('<2I', c, o)
            ranges = [struct.unpack_from('<4I', c, ro + size * j) for j in range(nr)]
            ranges = [(k, base, many, space) for k, many, base, space in ranges]
            first = ranges[0] if ranges else (0, 0, 0, 0)
            words += [0, first[1], first[3], 1] + [v for r in ranges for v in r]
            shown.append(('table', ranges))
        elif kind == 1:
            r, s, many = struct.unpack_from('<3I', c, o); words += [1, r, s, many]; shown.append(('constants', r, many))
        else:
            r, s = struct.unpack_from('<2I', c, o); words += [kind, r, s, 2]; shown.append(('bbbtu'[kind], r, s))
    return fnv(b''.join(struct.pack('<I', w) for w in words)), shown


def fnv(data):
    """FNV-1a: as `names::layout` and `names::program`."""
    h = 0xcbf29ce484222325
    for b in data: h = (h ^ b) * 0x100000001b3 % 2**64
    return h


# The programs the title runs in place of some of these where the host hands its reflections on as they were traced
# ("raw"), and those that ready its water's rays, which show there which way the water faces. Ours are for the most part
# the same as on the others, and go by the names they have there. A program of 0 is nobody's: VODKA's own numbers come
# in a line of their own, as another build's would (its programs by their own bytes; their layouts were not taken down).
RAW = """
want 4031c6c05fa7ec48 0 0 b128=0:129 U3=1:15 U4=1:17
want 1069ceb574bc92ca 0 0 b128=0:129 b129=1:12 t128=0:22 t129=1:1 T6=0:117 U0=1:10 U1=1:11
want 441c0b3940ddfa2d 0 0 b128=0:129 b129=1:12 t128=0:22 t129=1:1 T5=1:4 U0=1:10 U1=1:11
want 049459e0c78e0d50 0 0 b128=0:129 T6=1:9
want 11276d0c8bbe180a 0 0 b128=0:129 T6=1:9
have 4031c6c05fa7ec48 0 7fae17895c9f1e94 b128=0:129 b129=1:18 t128=0:22 t129=1:1 t130=0:34 T0=0:94 T1=1:6 T2=1:8 T3=1:4 T4=1:9 T5=0:56 T6=0:66 T7=0:86 T8=1:0 T9=1:5 T10=1:7 T11=1:10 T12=1:12 U0=1:13 U1=1:14 U2=1:16
have 1069ceb574bc92ca 0 6c5841c1811860f1 b128=0:129 b129=1:12 t128=0:22 t129=1:1 t130=0:25 t131=0:28 t132=0:34 T0=1:3 T1=1:7 T2=1:9 T3=0:66 T4=0:86 T5=0:117 T6=1:0 T7=1:2 U0=1:10 U1=1:11
have 441c0b3940ddfa2d 0 090e98903f2e705f b128=0:129 b129=1:12 t128=0:22 t129=1:1 t130=0:34 T0=1:3 T1=1:7 T2=1:9 T3=0:86 T4=1:0 T5=1:2 T6=1:4 U0=1:10 U1=1:11
have 049459e0c78e0d50 0 86b762070ae1a140 b128=0:129 b129=0:132 b130=1:18 t128=1:2 t129=0:25 T0=0:45 T1=1:0 T2=1:3 T3=1:4 T4=1:9 U0=1:12 U1=1:11 U2=1:10 U3=1:17 U4=1:14 U5=1:15 U6=1:16
have 11276d0c8bbe180a 0 c10bac42be9a7c1b b128=0:129 b129=0:132 b130=1:18 t128=0:28 t129=1:2 t130=0:25 T0=0:44 T1=1:5 T2=0:45 T3=0:66 T4=0:117 T5=1:0 T6=1:3 T7=1:4 T8=1:9 U0=1:12 U1=1:11 U2=1:10 U3=1:17 U4=1:14 U5=1:15 U6=1:16
"""


def table(out, ours, *others):
    """`registers.txt`: ours first, then each other way a pass is numbered."""
    entries = lambda m: ' '.join(f'{c}{r}={s}:{e}' for c, rows in (('b', m['b']), ('t', m['t']), ('T', m['T']), ('U', m['U'])) for r, s, e, *_ in rows)
    # What ours read there only where the build hands it over: names VODKA has no use for.
    more = {'71883e40620a567a': ' U3=1:16 U4=1:18'}
    ours = json.load(open(ours)); lines = ['# Written by tools/registers.py.']
    for h, m in sorted(ours.items()): lines.append(f"want {h} {m['layout']} {m['program']} {entries(m)}{more.get(h, '')}")
    for o in others:
        for h, m in sorted(json.load(open(o)).items()):
            if h not in ours: continue
            if m['program'] != ours[h]['program']: lines.append(f"have {h} {m['layout']} {m['program']} {entries(m)}")
            have = {(c, s, e): r for c, rows in (('b', m['b']), ('t', m['t']), ('T', m['T']), ('U', m['U'])) for r, s, e, *_ in rows}
            lost = [f'{c}{r}={s}:{e}' for c, rows in (('b', ours[h]['b']), ('t', ours[h]['t']), ('T', ours[h]['T']), ('U', ours[h]['U'])) for r, s, e, *_ in rows if (c, s, e) not in have]
            user = [u[:4] for u in m['user']] == [u[:4] for u in ours[h]['user']]
            print(h, 'same' if m['layout'] == ours[h]['layout'] else 'renamed', '' if user else f"USER DATA DIFFERS {ours[h]['user']} / {m['user']}", ('not there: ' + ' '.join(lost)) if lost else '')
    lines += RAW.strip().splitlines()
    open(out, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')


def main():
    if sys.argv[1] == 'table': return table(*sys.argv[2:])
    passes, cache, out = sys.argv[2:5]
    replaced = sys.argv[5] if len(sys.argv) > 5 else None
    want = {}
    for f in os.listdir(passes):
        if f.endswith('.dxil'):
            d = open(os.path.join(passes, f), 'rb').read()
            want.setdefault(len(d), []).append((f[:-5], d))
    lens, found, todo = sorted(want), {}, {h for v in want.values() for h, _ in v}

    for h in sorted(todo) if replaced else ():
        f = os.path.join(replaced, h + '.compute.dxil')
        if os.path.exists(f) and open(f, 'rb').read() == open(os.path.join(passes, h + '.dxil'), 'rb').read():
            found[h] = beside(replaced, h); todo.discard(h)

    def look(folder):
        # (Opening a file is what takes the time: several folders at once, and none once all are found.)
        for e in os.scandir(folder):
            size = e.stat().st_size
            if not todo: return
            if not any(n + 60 <= size <= n + 4000 for n in lens): continue
            with open(e.path, 'rb') as f:
                n = struct.unpack('<I', f.read(12)[8:])[0]
                if n not in want: continue
                rest = f.read()
            for h, d in want[n]:
                if h in todo and rest[:n] == d:
                    found[h] = body(b'VSH5' + struct.pack('<2I', 0, n) + rest); todo.discard(h)
    with ThreadPoolExecutor(8) as pool:
        list(pool.map(look, [d.path for d in os.scandir(cache) if d.is_dir()]))
    for h, m in found.items():
        h2, m['root'] = layout(open(os.path.join(passes, h + '.root'), 'rb').read()); m['layout'] = f'{h2:016x}'
        m['program'] = f"{fnv(open(os.path.join(passes, h + '.dxil'), 'rb').read()):016x}"
    json.dump(found, open(out, 'w'), indent=None)
    for h in sorted(h for v in want.values() for h, _ in v):
        m = found.get(h)
        print(h, 'NOT FOUND' if not m else f"{'replaced ' + str(m['shift']) + str(m['views']) if 'replaced' in m else 'user ' + str([(u[0], u[2]) for u in m['user']])} b{len(m['b'])} t{len(m['t'])} T{len(m['T'])} U{len(m['U'])} s{len(m['s'])} statics{len(m['statics'])}")


if __name__ == '__main__':
    main()
