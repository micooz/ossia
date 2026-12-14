// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
use super::*;
use cluster::{dot, mean, V};
use midly::{
    Format, Header, MetaMessage as M, MidiMessage as Msg, Smf, Timing, TrackEvent as E,
    TrackEventKind as K,
};
#[derive(Deserialize)]
struct Layer {
    w: V,
    b: V,
}
#[derive(Deserialize)]
struct Head {
    th: Vec<Layer>,
}
#[derive(Deserialize)]
struct Table {
    names: Vec<String>,
    programs: Vec<u8>,
    credit: Vec<V>,
}
pub struct Out(Head, Table);

// The pitched model can also assign GM program 47. Only tracks emitted by
// the separate percussion model are already on the original time base.
struct Track<'a> {
    name: &'a str,
    program: Option<u8>,
    notes: Vec<Note>,
    percussion: bool,
}
pub fn load(path: &Path) -> Result<Out> {
    let head: Head = serde_json::from_slice(&std::fs::read(path.join("grouper-head.json"))?)?;
    ensure!(head.th.len() == 3, "invalid track head");
    for (layer, (input, output)) in head.th.iter().zip([(182, 176), (176, 176), (176, 73)]) {
        ensure!(
            layer.b.len() == output
                && layer.w.len() == input * output
                && layer.w.iter().chain(&layer.b).all(|x| x.is_finite()),
            "invalid track head dimensions or weights"
        );
    }
    let table: Table = serde_json::from_str(include_str!("instruments.json"))?;
    Ok(Out(head, table))
}
impl Out {
    fn name(&self, ns: &[Note], f: &cluster::Features, ids: &[usize]) -> usize {
        let mut x = mean(&f.h, ids);
        let p = mean(&f.p, ids);
        let keys: V = ids.iter().map(|&i| ns[i].key as f64 / 64. - 1.).collect();
        let n = keys.len() as f64;
        let avg = keys.iter().sum::<f64>() / n;
        let std = (keys.iter().map(|v| (v - avg).powi(2)).sum::<f64>() / n).sqrt();
        let ov = |i: usize, j: usize| {
            ns[i]
                .off
                .max(ns[i].on + 0.02)
                .min(ns[j].off.max(ns[j].on + 0.02))
                > ns[i].on.max(ns[j].on) + 0.03
        };
        let poly = if n > 3000. {
            0.
        } else {
            ids.iter()
                .filter(|&&i| ids.iter().filter(|&&j| ov(i, j)).nth(1).is_some())
                .count() as f64
                / n
        };
        x.extend([
            avg,
            std,
            keys.iter().copied().fold(1e9, f64::min),
            keys.iter().copied().fold(-1e9, f64::max),
            n.ln_1p() / 5.,
            poly,
        ]);
        for (j, l) in self.0.th.iter().enumerate() {
            x =
                l.w.chunks_exact(x.len())
                    .zip(&l.b)
                    .map(|(w, b)| {
                        let v = dot(w, &x) + b;
                        if j + 1 == self.0.th.len() {
                            v
                        } else {
                            0.5 * v * (1. + libm::erf(v / 2f64.sqrt()))
                        }
                    })
                    .collect()
        }
        let top = x.iter().copied().fold(-1e9, f64::max);
        let q: V = x
            .iter()
            .zip(p)
            .map(|(a, b)| ((a - top) * 0.5).exp() * b.max(1e-9).sqrt())
            .collect();
        (0..q.len())
            .max_by(|&a, &b| dot(&self.1.credit[a], &q).total_cmp(&dot(&self.1.credit[b], &q)))
            .unwrap()
    }
    pub fn write(
        &self,
        path: &Path,
        ns: &[Note],
        hits: &drums::Hits,
        r: f64,
        wins: &[groups::Win],
    ) -> Result<()> {
        let mut groups: Vec<(usize, Vec<usize>)> = vec![];
        if !ns.is_empty() {
            let f = cluster::decode(ns, wins);
            for ids in &f.parts {
                let k = self.name(ns, &f, ids);
                if let Some((_, g)) = groups.iter_mut().find(|g| g.0 == k) {
                    g.extend_from_slice(ids)
                } else {
                    groups.push((k, ids.clone()))
                }
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.1.len()));

        let mut tracks = vec![];
        for (k, mut ids) in groups {
            ids.sort_by(|&a, &b| {
                ns[a]
                    .key
                    .cmp(&ns[b].key)
                    .then(ns[a].on.total_cmp(&ns[b].on))
            });
            let mut keep: Vec<Note> = vec![];
            for &i in &ids {
                let a = ns[i];
                if keep
                    .last()
                    .is_some_and(|v| v.key == a.key && (a.on - v.on) as f64 * r <= 0.03)
                {
                    continue;
                }
                keep.push(a)
            }
            keep.sort_by(|a, b| a.on.total_cmp(&b.on));

            tracks.push(Track {
                name: &self.1.names[k],
                program: Some(self.1.programs[k]),
                notes: keep,
                percussion: false,
            });
        }
        if !hits.timpani.is_empty() {
            tracks.push(Track {
                name: "Timpani",
                program: Some(47),
                notes: hits.timpani.clone(),
                percussion: true,
            });
        }
        if !hits.drums.is_empty() {
            tracks.push(Track {
                name: "drums",
                program: None,
                notes: hits.drums.clone(),
                percussion: true,
            });
        }
        ensure!(!tracks.is_empty(), "Dettato found no notes in this audio");
        midi(path, tracks, r)
    }
}
fn midi(path: &Path, tracks: Vec<Track<'_>>, r: f64) -> Result<()> {
    let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(480.into())));
    let meta = |m| E {
        delta: 0.into(),
        kind: K::Meta(m),
    };
    smf.tracks
        .push(vec![meta(M::Tempo(500000.into())), meta(M::EndOfTrack)]);
    for (
        i,
        Track {
            name,
            program: prog,
            notes,
            percussion,
        },
    ) in tracks.into_iter().enumerate()
    {
        let ch = if prog.is_none() {
            9
        } else {
            (i % 15 + usize::from(i % 15 >= 9)) as u8
        };
        let msg = |d: u32, message| E {
            delta: d.into(),
            kind: K::Midi {
                channel: ch.into(),
                message,
            },
        };
        let mut events = vec![meta(M::TrackName(name.as_bytes()))];
        if let Some(p) = prog {
            events.push(msg(0, Msg::ProgramChange { program: p.into() }))
        }
        let mut ev = vec![];
        for n in notes {
            let a = if percussion { 1. } else { r };
            let t = n.on as f64 * a;
            let on = (t * 960.).round() as u32;
            let off = ((n.off as f64 * a).max(t + 0.02) * 960.).round() as u32;
            let vel = if percussion {
                (127. * n.conf).round()
            } else {
                20. + 107. * n.conf
            };
            ev.push((on, true, n.key, vel.clamp(1., 127.) as u8));
            ev.push((off, false, n.key, 64));
        }
        ev.sort_by_key(|e| (e.0, e.1));
        let mut last = 0;
        for (t, on, k, v) in ev {
            let key = (k as u8).into();
            let vel = v.into();
            events.push(msg(
                t - last,
                if on {
                    Msg::NoteOn { key, vel }
                } else {
                    Msg::NoteOff { key, vel }
                },
            ));
            last = t;
        }
        events.push(meta(M::EndOfTrack));
        smf.tracks.push(events);
    }
    smf.save(path)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/dettato/output.rs"]
mod tests;
