from collections import Counter, defaultdict
from functools import lru_cache
from fractions import Fraction as F
import json, xml.etree.ElementTree as ET
STEP=dict(zip('CDEFGAB',(0,2,4,5,7,9,11)))

def slur_pairs(events):
    """Compare endpoints, allowing each converter to choose its own IDs."""
    active = {}
    pairs = Counter()
    for key, action, time in events:
        if action == "start" and key not in active:
            active[key] = time
        elif action == "stop" and key in active:
            pairs[active.pop(key), time] += 1
        else:
            return None
    return None if active else pairs


def metered_ties(notes, grace_stops):
    """A tie ending on a grace head ends the metered duration at that beat."""
    result = []
    for pitch, onset, duration, voice, staff, tied in notes:
        key = pitch, onset + duration, voice, staff
        if tied and grace_stops[key]:
            grace_stops[key] -= 1
            tied = False
        result.append((pitch, onset, duration, voice, staff, tied))
    return result


def parse_xml(path, *, qualify_voices=False, resolve_grace_ties=False):
    grace_stops = Counter()
    slurs = []
    notes=[]; clefs=defaultdict(dict); boundaries=[]
    for part in ET.parse(path).getroot().findall('part'):
        origin=F(0); div=1; nstaff=1
        for bar in part.findall('measure'):
            boundaries.append(origin)
            cur=high=chord=F(0)
            for el in bar:
                duration=F(int(el.findtext('duration','0')),div)
                if el.tag=='attributes':
                    div=int(el.findtext('divisions',str(div))); nstaff=int(el.findtext('staves',str(nstaff)))
                    for c in el.findall('clef'):
                        sign=c.findtext('sign'); line=int(c.findtext('line',{'G':'2','F':'4','C':'3'}.get(sign,'3')))
                        glyph=('clefs.'+sign,2*(line-3),int(c.findtext('clef-octave-change','0'))*7)
                        for sid in ([c.get('number')] if c.get('number') else map(str,range(1,nstaff+1))): clefs[sid][origin+cur]=glyph
                elif el.tag=='note':
                    grace = el.find('grace') is not None
                    if grace:
                        duration = F(0)
                    if el.find('chord') is None: chord=cur;cur+=duration
                    high=max(high,chord+duration)
                    for slur in el.findall('notations/slur'):
                        if slur.get('type') in ('start', 'stop'):
                            key = (part.get('id'), slur.get('number', '1'))
                            slurs.append((key, slur.get('type'), origin + chord))
                    if grace and not resolve_grace_ties:
                        continue
                    p=el.find('pitch')
                    if p is not None:
                        pitch=12*(1+int(p.findtext('octave')))+STEP[p.findtext('step')]+F(p.findtext('alter','0'))
                        ties={t.get('type') for t in el.findall('tie')}
                        voice = el.findtext('voice', '1')
                        if qualify_voices:
                            voice = (part.get('id'), voice)
                        if grace:
                            if 'stop' in ties:
                                grace_stops[int(pitch), origin + chord, voice, el.findtext('staff', '1')] += 1
                            continue
                        notes.append((int(pitch),origin+chord,duration,voice,el.findtext('staff','1'),'start' in ties))
                elif el.tag=='backup':cur-=duration
                elif el.tag=='forward':cur+=duration;high=max(high,cur)
            origin+=high
    if grace_stops:
        notes = metered_ties(notes, grace_stops)
    return notes,clefs,boundaries,slur_pairs(slurs)

def parse_ly(path, *, resolve_grace_ties=False):
    grace_stops = Counter()
    slurs = []
    contexts={}; notes=[]; tied=set(); clefs=defaultdict(dict)
    for line in path.read_text().splitlines():
        e=json.loads(line)
        if e[0]=='context': contexts[e[1]]=(e[2],e[3],e[4]); continue
        if e[0] == 'slur-event':
            direction, number = e[4][:2]
            slurs.append(((e[1], number), 'start' if direction == -1 else 'stop', 4*F(*e[2][0])))
        if e[0]=='clef':
            glyph,line,trans=e[4];clefs[e[1]][4*F(*e[2][0])]=(glyph.removesuffix('_change'),line,trans)
        grace_stop = resolve_grace_ties and e[0] == 'tied-stop' and F(*e[2][1])
        if not grace_stop and (e[0] not in ('note','tied-head') or F(*e[2][1])):continue
        kind,cid,t,loc,p=e; idx,oct,alt=p[0]; pitch=int(12*(oct+1)+STEP['CDEFGAB'[idx]]+F(*alt)); pos=4*F(*t[0])
        if kind=='tied-head':tied.add((cid,pos,pitch));continue
        parent=cid
        while parent in contexts and contexts[parent][1] not in ('Staff','TabStaff','RhythmicStaff'): parent=contexts[parent][0]
        if grace_stop:
            grace_stops[pitch, pos, str(cid), str(parent)] += 1
            continue
        notes.append((pitch,pos,4*F(*p[1][0]),str(cid),str(parent)))
    marked = [(*n, (int(n[3]), n[1], n[0]) in tied) for n in notes]
    if grace_stops:
        marked = metered_ties(marked, grace_stops)
    return marked,{str(k):v for k,v in clefs.items()},contexts,slur_pairs(slurs)

def pairs(src,dst,field):
    left=sorted({x[field] for x in src}); right=sorted({x[field] for x in dst})
    # Match groups using exact pitch/onset/length overlap; labels may differ.
    a={k:Counter(x[:3] for x in src if x[field]==k) for k in left}
    b={k:Counter(x[:3] for x in dst if x[field]==k) for k in right}
    weights=[[sum((a[x]&b[y]).values()) for y in right] for x in left]
    if len(right)>18: return {},0
    @lru_cache(None)
    def dp(i,mask):
        if i==len(left):return (0,())
        best=dp(i+1,mask); best=(best[0],(-1,)+best[1])
        for j in range(len(right)):
            if not mask>>j&1:
                v,rest=dp(i+1,mask|1<<j); cand=(v+weights[i][j],(j,)+rest)
                if cand[0]>best[0]:best=cand
        return best
    score,idx=dp(0,0);return {left[i]:right[j] for i,j in enumerate(idx) if j>=0 and weights[i][j]},score

def purify(clefs, mapped=None):
    out=[]
    for staff,timeline in clefs.items():
        if mapped is not None:
            if staff not in mapped:continue
            staff=mapped[staff]
        prev=None
        for pos,clef in sorted(timeline.items()):
            if clef!=prev:
                out.append((staff,pos,clef));prev=clef
    return Counter(out)

def xml_hygiene(path):
    """Inspect structural and notation fidelity details of a MusicXML file."""
    root = ET.parse(path).getroot()
    rest_stems = 0
    empty_voice_forwards = 0
    non_dyadic_voice_forwards = 0
    dynamics = Counter()
    meter_vis = defaultdict(set)
    rest_positions = Counter()
    for part in root.findall('part'):
        origin = F(0)
        div = 1
        nstaff = 1
        clefs = defaultdict(dict)
        positioned_rests = []
        for bar in part.findall('measure'):
            cur = high = chord = F(0)
            children = list(bar)
            for idx, el in enumerate(children):
                duration = F(int(el.findtext('duration', '0')), div)
                if el.tag == 'attributes':
                    div = int(el.findtext('divisions', str(div)))
                    nstaff = int(el.findtext('staves', str(nstaff)))
                    for t in el.findall('time'):
                        meter_vis[origin + cur].add(t.get('print-object') != 'no')
                    for c in el.findall('clef'):
                        sign = c.findtext('sign')
                        line = int(c.findtext('line', {'G': '2', 'F': '4', 'C': '3'}.get(sign, '3')))
                        base = {'G': 4 * 7 + 4, 'F': 3 * 7 + 3, 'C': 4 * 7}.get(sign)
                        clef_pos = 2 * (line - 3)
                        for sid in ([c.get('number')] if c.get('number') else map(str, range(1, nstaff + 1))):
                            clefs[sid][origin + cur] = (base, clef_pos) if base is not None else None
                elif el.tag == 'direction':
                    off = F(int(el.findtext('offset', '0')), div)
                    for dyn in el.findall('direction-type/dynamics/*'):
                        name = dyn.text if dyn.tag == 'other-dynamics' else dyn.tag
                        if name:
                            dynamics[(origin + cur + off, name)] += 1
                elif el.tag == 'note':
                    grace = el.find('grace') is not None
                    if grace:
                        duration = F(0)
                    if el.find('chord') is None:
                        chord = cur
                        cur += duration
                    high = max(high, chord + duration)
                    rest = el.find('rest')
                    if rest is not None:
                        if el.find('stem') is not None:
                            rest_stems += 1
                        dstep = rest.findtext('display-step')
                        doct = rest.findtext('display-octave')
                        if dstep and doct and dstep in 'CDEFGAB':
                            positioned_rests.append((el.findtext('staff', '1'), origin + chord, dstep, int(doct)))
                elif el.tag == 'backup':
                    cur -= duration
                    j = idx + 1
                    while j < len(children) and children[j].tag == 'forward' and children[j].find('voice') is not None:
                        j += 1
                    if j > idx + 1 and (j >= len(children) or children[j].tag in ('backup', 'barline')):
                        empty_voice_forwards += 1
                elif el.tag == 'forward':
                    cur += duration
                    high = max(high, cur)
                    if el.find('voice') is not None and duration > 0:
                        whole = duration / 4
                        if whole.denominator & (whole.denominator - 1):
                            non_dyadic_voice_forwards += 1
            origin += high
        for sid, pos, dstep, doct in positioned_rests:
            timeline = clefs.get(sid, {})
            active = None
            for t in sorted(timeline):
                if t <= pos:
                    active = timeline[t]
            if active is not None:
                base, clef_pos = active
                diatonic = doct * 7 + 'CDEFGAB'.index(dstep)
                rest_positions[(pos, diatonic - (base - clef_pos))] += 1
    return {
        'rest_stems': rest_stems,
        'empty_voice_forwards': empty_voice_forwards,
        'non_dyadic_voice_forwards': non_dyadic_voice_forwards,
        'dynamics': dynamics,
        'all_meters': set(meter_vis),
        'hidden_meters': {t for t, vis in meter_vis.items() if vis == {False}},
        'rest_positions': rest_positions,
    }


def ly_hygiene(path):
    """Extract visible dynamics, meter visibility and positioned rests from notation.jsonl."""
    contexts = {}
    clefs = defaultdict(dict)
    time_sig_vis = defaultdict(set)
    visible_dynamics = Counter()
    last_dyn_by_voice = {}
    rest_positions = []
    for line in path.read_text().splitlines():
        e = json.loads(line)
        kind = e[0]
        if kind == 'context':
            contexts[e[1]] = (e[2], e[3], e[4])
            continue
        if kind == 'clef':
            glyph, _, _ = e[4]
            clefs[e[1]][4 * F(*e[2][0])] = glyph.removesuffix('_change')
        elif kind == 'time-signature-visible':
            time_sig_vis[4 * F(*e[2][0])].add(bool(e[4][0]))
        elif kind == 'dynamic':
            pos = 4 * F(*e[2][0])
            text = e[4][0]
            visible = e[4][1] if len(e[4]) > 1 else True
            if visible and last_dyn_by_voice.get(e[1]) != pos:
                last_dyn_by_voice[e[1]] = pos
                visible_dynamics[(pos, text)] += 1
        elif kind == 'rest-position':
            pos = 4 * F(*e[2][0])
            parent = e[1]
            while parent in contexts and contexts[parent][1] not in ('Staff', 'TabStaff', 'DrumStaff', 'RhythmicStaff'):
                parent = contexts[parent][0]
            rest_positions.append((parent, pos, e[4][0]))
    pitched_rest_positions = Counter()
    for staff, pos, staff_pos in rest_positions:
        timeline = clefs.get(staff, {})
        active = None
        for t in sorted(timeline):
            if t <= pos:
                active = timeline[t]
        if active in ('clefs.G', 'clefs.F', 'clefs.C'):
            pitched_rest_positions[(pos, staff_pos)] += 1
    return {
        'visible_dynamics': visible_dynamics,
        'hidden_meters': {t for t, vis in time_sig_vis.items() if vis == {False}},
        'visible_meters': {t for t, vis in time_sig_vis.items() if True in vis},
        'rest_positions': pitched_rest_positions,
    }


def evaluate(d):
    a,ac,boundaries,source_slurs=parse_xml(d/'input.musicxml'); b,bc,contexts,dest_slurs=parse_ly(d/'notation.jsonl')
    xh = xml_hygiene(d/'input.musicxml'); lh = ly_hygiene(d/'notation.jsonl')
    aa=Counter(n[:2] for n in a);bb=Counter(n[:2] for n in b)
    al=Counter(n[:3] for n in a);bl=Counter(n[:3] for n in b)
    at=Counter(n[:3] for n in a if n[5]);bt=Counter(n[:3] for n in b if n[5])
    vm,vscore=pairs(a,b,3); sm,sscore=pairs(a,b,4)
    # Compare voice grouping within each input measure. This tolerates generated
    # temporary context IDs while still requiring simultaneous voices to stay apart.
    from bisect import bisect_right
    ag=defaultdict(list); bg=defaultdict(list)
    for n in a:ag[bisect_right(boundaries,n[1])-1].append(n)
    for n in b:bg[bisect_right(boundaries,n[1])-1].append(n)
    local_voice=0; local_unchecked=0
    for i, group in ag.items():
        if len({n[3] for n in bg[i]})>18:local_unchecked+=1;continue
        local_voice+=pairs(group,bg[i],3)[1]
    inv={v:k for k,v in sm.items()}
    # Staff mapping needs pitched notes. Without a source clef or any
    # notes there is no reference staff to compare.
    unmapped = sorted(set(bc)-set(inv)) if a or b or ac else []
    cs=purify(ac);cd=purify(bc,inv)
    return {'source_notes':len(a),'dest_notes':len(b),'onset_match':sum((aa&bb).values()),'duration_and_onset_match':sum((al&bl).values()),'ties_source':sum(at.values()),'ties_dest':sum(bt.values()),'ties_matched':sum((at&bt).values()),'voice_matched_notes_global_context':vscore if len(set(n[3] for n in b))<=18 else None,'voice_matched_notes_per_measure':local_voice,'voice_unchecked_measures':local_unchecked,'source_voices':len(set(n[3] for n in a)),'dest_voices':len(set(n[3] for n in b)),'voice_map':vm,'staff_map':sm,'source_clefs_including_initial':sum(cs.values()),'dest_clefs_including_initial_mapped':sum(cd.values()),'clefs_matched':sum((cs&cd).values()),'unmapped_dest_clef_staffs':unmapped,
            'slurs_matched':source_slurs is not None and source_slurs == dest_slurs,
            'source_hidden_meters':len(xh['hidden_meters']),
            'hidden_meters_matched':xh['hidden_meters'] <= lh['hidden_meters'],
            'source_visible_dynamics':sum(xh['dynamics'].values()),
            'dest_visible_dynamics':sum(lh['visible_dynamics'].values()),
            'source_rest_stems':xh['rest_stems'],
            'source_empty_voice_forwards':xh['empty_voice_forwards'],
            'source_non_dyadic_voice_forwards':xh['non_dyadic_voice_forwards'],
            'source_rest_positions':sum(xh['rest_positions'].values()),
            'dest_rest_positions':sum(lh['rest_positions'].values())}
