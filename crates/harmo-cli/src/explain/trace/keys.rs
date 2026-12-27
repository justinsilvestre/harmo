//! How the trace says what brought a key in, settled it or confirmed it, and how it stands for a reading. Each event is
//! told from the chords in which an interpretation heard it, with where they began and, where not all of a chord's notes
//! sound, which do.

use super::words::{self, Music, cited, line, listed, pitch_against, stated};
use harmo::engine::search::listener::keys::NamedIn;
use harmo::engine::search::listener::trace::conditions::{self as c, Condition};
use harmo::engine::search::listener::trace::{
    Came, KeyEvent, KeyHeard, KeyNamed, KeyStands, KeysHeld, Record, Settle, Stands,
};
use harmo::pitch::Tpc;
use harmo::rules::key::given_up::Left;
use harmo::rules::key::in_play::{Sign, raised_sixth_rises};
use harmo::rules::key::mode::mode_heard_last;
use harmo::rules::key::sign::{LOOK_AHEAD, is_dominant_of, slices_over_bass};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::diatonic::is_diatonic;
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// The step that says how the reading's key stood where its chord entered at slice `start`.
pub fn key_step(record: &Record, music: Music, start: usize) -> Option<String> {
    let opened: Vec<&(KeyNamed, usize)> =
        record.keys.iter().filter(|(named, _)| named.slice == start).collect();
    let (clause, condition) = key_clause(record.target.reading.key, &opened, music)?;
    Some(line(&format!("{}: {clause}", music.place(start)), &condition))
}

/// The step that says how the reading's key stands in the interpretations that give the moment the reading.
pub fn key_step_at_moment(record: &Record, music: Music) -> Option<String> {
    let slice = record.followed.first()?.0.slice;
    let (clause, condition) = key_clause_at_moment(record, music)?;
    Some(line(&format!("{}: {clause}", music.place(slice)), &condition))
}

/// How the reading's key stands in the interpretations that give the moment the reading, as a clause with its condition.
pub fn key_clause_at_moment(record: &Record, music: Music) -> Option<(String, Condition)> {
    let followed: Vec<&(KeyNamed, usize)> = record.followed.iter().collect();
    key_clause(record.target.reading.key, &followed, music)
}

/// How `key` stands in most of the interpretations given, as a clause with its condition. Where the others hold it otherwise,
/// or others do not hold it as the current key, the clause says that it goes for some.
fn key_clause(key: Key, names: &[&(KeyNamed, usize)], music: Music) -> Option<(String, Condition)> {
    let kind = |named: &KeyNamed| named.stands.as_ref().map(|s| s.stands);
    let count = |of: Option<Stands>| {
        names.iter().filter(|(named, _)| kind(named) == of).map(|(_, count)| count).sum::<usize>()
    };
    let kinds = [Some(Stands::Established), Some(Stands::Opening), Some(Stands::Local), None];
    let most = kinds.into_iter().rev().max_by_key(|&kind| count(kind)).filter(|&kind| count(kind) > 0)?;
    let of_most: Vec<&KeyNamed> =
        names.iter().map(|(named, _)| named).filter(|named| kind(named) == most).collect();
    let is_own = |named: &&&KeyNamed| named.stands.as_ref().is_some_and(|stands| stands.key == key);
    let named = of_most.iter().find(is_own).or(of_most.first())?;
    let same_held = of_most.iter().filter(|other| other.established == named.established);
    let came = Came::told(same_held.filter_map(|other| other.stands?.came));
    let (clause, condition) = match &named.stands {
        Some(stands) => stands_clause(key, (named, stands), came, music),
        None => not_in_force(key, named, music),
    };
    let goes_for_all = count(most) == names.iter().map(|(_, count)| count).sum::<usize>()
        && (most != Some(Stands::Established) || named.in_all);
    match goes_for_all || condition.says == c::OPENING_READING.says {
        true => Some((clause, condition)),
        false => Some((format!("in some interpretations, {clause}"), condition)),
    }
}

/// How `key` stands where the key on its tonic is in force, by the event told.
fn stands_clause(
    key: Key,
    (named, stands): (&KeyNamed, &KeyStands),
    came: Option<Came>,
    music: Music,
) -> (String, Condition) {
    let name = words::key(key);
    let mode = other_mode(key, (stands.key, named.slice), music);
    match stands.stands {
        Stands::Opening if stands.key != key => {
            let clause = format!(
                "{name} is the other mode of {}, one of the possible keys from the start",
                words::key(stands.key)
            );
            (clause, c::PARALLEL_MODE)
        }
        Stands::Opening => {
            let clause = format!(
                "{name} is one of the possible keys from the start, those whose scale holds every note so far, or \
                 whose tonic opened the music"
            );
            (clause, c::OPENING_READING)
        }
        Stands::Established => {
            let how = came.map(|came| established_by(&came, music));
            let the = if matches!(came, Some(Came::Settled(..))) { "the key" } else { "the current key" };
            match how {
                Some((how, condition)) => (format!("{name} is {the}: {how}{mode}"), condition),
                None => (format!("{name} is {the}{mode}"), c::KEY_HELD),
            }
        }
        Stands::Local | Stands::AtCadence => {
            let lead = format!(
                "{name} is also possible here, as a local key beside {}",
                words::key(named.established)
            );
            match came {
                Some(Came::Signed(heard)) => {
                    (format!("{lead}: {}{mode}", brings_in(&heard, music)), of_event(&heard))
                }
                _ => (format!("{lead}{mode}"), c::KEY_HEARD),
            }
        }
    }
}

/// Why a chord is named in a key that is not in force, as the search decided it.
fn not_in_force(key: Key, named: &KeyNamed, music: Music) -> (String, Condition) {
    let (name, held) = (words::key(key), words::key(named.established));
    match named.named {
        NamedIn::OpeningScale | NamedIn::Opening => {
            let clause = format!(
                "no sign has settled the key yet, and {name}'s scale holds every note so far, so the chord may be named in it"
            );
            (clause, stated(c::OPENING_READING))
        }
        NamedIn::SignAhead => {
            let is_new = |tpc: Tpc| key.is_scale_tone(tpc) && !named.established.is_scale_tone(tpc);
            let ahead = first_ahead(named.slice, is_new, music).map_or(String::new(), |(note, at)| {
                format!(
                    ", but {}, a note of {name} foreign to {held}, sounds at {}",
                    pitch_against(note, named.established),
                    music.place(at)
                )
            });
            let clause = format!(
                "{name} has not been brought in yet beside {held}{ahead}, so the chord, which both keys have, may \
                 be named in it before its sign"
            );
            (clause, c::of_fate(harmo::engine::search::listener::trace::Fate::PivotUnborne))
        }
        NamedIn::NoneInPlay => {
            let clause = format!(
                "{name} is not in force, but neither is any key in which an interpretation names its chord here, so \
                 none is ruled out for that"
            );
            (clause, c::of_fate(harmo::engine::search::listener::trace::Fate::KeyOutOfPlay))
        }
        _ => {
            let clause = format!("{name} was in force until this chord began");
            (clause, c::of_fate(harmo::engine::search::listener::trace::Fate::KeyOutOfPlay))
        }
    }
}

/// Says why a chord may be named in `key` where the key in force on its tonic, `in_force`, is in the other mode; nothing where
/// it is in the same one.
fn other_mode(key: Key, (in_force, slice): (Key, usize), music: Music) -> String {
    if in_force.mode == key.mode {
        return String::new();
    }
    let third = if key.mode == Mode::Major { key.tonic + 4 } else { key.tonic - 3 };
    let heard = mode_heard_last(key.tonic, music.slices, slice) == Some(key.mode);
    let because = match heard {
        true => format!(", since {}, the third of that mode, was heard last", pitch_against(third, in_force)),
        false => String::new(),
    };
    format!(
        "; while {} is in force, a chord may be named in {} too{because}",
        words::key(in_force),
        words::key(key)
    )
}

/// Says how a key came to be the key held: "the C minor triad from m. 8, beat 2 follows the G major triad from m. 8, beat 1, its
/// dominant, and that settled the key".
fn established_by(came: &Came, music: Music) -> (String, Condition) {
    match came {
        Came::Settled(at, Settle::OpeningTonic, _) | Came::Settled(at, _, None) => {
            let way = if let Came::Settled(_, way, _) = came { Some(*way) } else { None };
            let condition = c::of_settle(way);
            (format!("{} settled it at {}", condition.says, music.place(*at)), stated(condition))
        }
        Came::Settled(_, way, Some(heard)) => {
            let cadence = if *way == Settle::TonicAfterDominant { "" } else { ", heard as a cadence" };
            let clause = format!("{}{cadence}, which settled the key", follows(heard, music));
            (clause, stated(c::of_settle(Some(*way))))
        }
        Came::Confirmed(at, Some(heard)) => {
            let clause = format!(
                "{}, heard as a cadence, and a new group begins at {}, which confirmed the key in place of {}",
                follows(heard, music),
                music.place(*at),
                words::key(heard.held)
            );
            (clause, c::CONFIRMED)
        }
        Came::Confirmed(at, None) => {
            (format!("a new group begins at {} after a cadence in it", music.place(*at)), c::CONFIRMED)
        }
        Came::TookOver(given_up) => {
            let heard = match given_up.why {
                Left::Cadence => "after a cadence in it, the notes state a chord that it has",
                Left::OpeningTonic => "the notes state a dominant of it, a chord that it has",
            };
            let before = words::key(given_up.key);
            let at = music.where_sounding(given_up.at);
            let clause = format!("at {at}, {heard} and {before} lacks, so {before} is given up");
            (clause, c::of_given_up(given_up.why))
        }
        Came::Signed(heard) | Came::AtCadence(heard) => (brings_in(heard, music), of_event(heard)),
        Came::FromStart => ("it is possible from the start".to_string(), c::OPENING_READING),
    }
}

fn of_event(heard: &KeyHeard) -> Condition {
    match heard.event {
        KeyEvent::Sign(sign) => c::of_sign(sign),
        KeyEvent::Settle(way) => c::of_settle(Some(way)),
        KeyEvent::Cadence | KeyEvent::Confirmed => c::CONFIRMED,
    }
}

/// Says how a sign brought a key in, in the chord in which it was heard: "from m. 12, beat 1, the notes are heard as V7/V in B♭
/// major (C–E–G–B♭), whose E♮ lies outside B♭ major, and that points to F major".
pub fn brings_in(heard: &KeyHeard, music: Music) -> String {
    let KeyHeard { event, key, held, slice, chord, start, .. } = *heard;
    let KeyEvent::Sign(sign) = event else { return follows(heard, music) };
    let name = words::key(key);
    let heard_chord = chord_from(chord, (start, slice), music);
    let outside = foreign(heard, music);
    match sign {
        Sign::Applied => {
            let figure = words::reading(&Label::new(held, Some(key), chord, chord.root));
            let sound = which_sound(chord, (start, slice), music);
            format!(
                "from {}, the notes are heard as {figure} ({}{sound}){outside}, which points to {name}",
                music.place(start),
                words::notes_of(chord)
            )
        }
        Sign::TonicAfterDominant => follows(heard, music),
        Sign::TonicSixFour => six_four(heard, music),
        Sign::Direct => format!("{heard_chord}, {name}'s tonic, begins a phrase{outside}"),
        Sign::Subtonic => subtonic(heard, music),
        Sign::AugmentedSixth => format!("{heard_chord} leads to the dominant of {name}{outside}"),
        Sign::Return if is_diatonic(chord, key) && !is_diatonic(chord, held) => {
            format!(
                "{name} was held before, and {heard_chord} is a chord of it and not of {}{outside}",
                words::key(held)
            )
        }
        Sign::Return => format!("{name} was held before, and {}", follows(heard, music)),
    }
}

/// Says that a key's tonic follows its dominant: "the C minor triad from m. 8, beat 2 follows the G major triad from m. 8, beat
/// 1, its dominant".
fn follows(heard: &KeyHeard, music: Music) -> String {
    let tonic = chord_from(heard.chord, (heard.start, heard.slice), music);
    match heard.before.filter(|(chord, _)| is_dominant_of(*chord, heard.key)) {
        Some((chord, from)) => {
            let relation = match chord.quality {
                Quality::Major | Quality::DominantSeventh => "its dominant",
                _ => "the chord on its leading tone",
            };
            let dominant = chord_from(chord, (from, heard.start.saturating_sub(1)), music);
            format!("{tonic} follows {dominant}, {relation}")
        }
        None => format!("{tonic} follows a dominant of it"),
    }
}

/// Says that the chord is a key's cadential six-four, with where its bass is, and where the leading tone comes over it.
fn six_four(heard: &KeyHeard, music: Music) -> String {
    let KeyHeard { key, slice, chord, start, .. } = *heard;
    let bass = key.tonic + 1;
    let is_lowest = |at: usize| music.slices[at].bass().is_some_and(|note| note.tpc == bass);
    let though = match (start..=slice).any(is_lowest) {
        true => String::new(),
        false => format!(" as its bass, though {} is not the lowest note there", words::pitch(bass)),
    };
    let has_leading_tone = |at: &usize| music.slices[*at].notes.iter().any(|note| note.tpc == key.tonic + 5);
    let resolved = slices_over_bass(bass, music.slices, slice).find(has_leading_tone);
    let resolved = resolved.map_or(String::new(), |at| {
        format!(
            ", and {} comes over that bass at {}",
            pitch_against(key.tonic + 5, heard.held),
            music.place(at)
        )
    });
    let six_four = chord_from(chord, (start, slice), music);
    format!(
        "{six_four} is heard over {}{though}{resolved}, as {}'s tonic six-four going to its dominant",
        words::pitch(bass),
        words::key(key)
    )
}

/// Says how a minor key's raised sixth is used as the leading tone of the key on its lowered seventh.
fn subtonic(heard: &KeyHeard, music: Music) -> String {
    let KeyHeard { key, slice, chord, start, before, .. } = *heard;
    let minor = Key::new(key.tonic + 2, Mode::Minor);
    let raised = pitch_against(key.tonic + 5, minor);
    let used =
        format!("the raised sixth of {}, used as the leading tone of {}", words::key(minor), words::key(key));
    match before {
        _ if raised_sixth_rises(minor, music.slices, slice) => {
            format!("{raised}, {used}, moves up to {} at {}", words::pitch(key.tonic), music.place(slice))
        }
        Some((dominant, from)) => format!(
            "{} follows {}, which has {raised}, {used}",
            chord_from(chord, (start, slice), music),
            chord_from(dominant, (from, start.saturating_sub(1)), music)
        ),
        None => format!("the notes have {raised}, {used}"),
    }
}

/// Names a chord with where it was heard to begin: "the G major triad from m. 8, beat 1", and, where not all its notes sound over
/// the slices given, "the G major triad from m. 8, beat 1 (of its notes only G and D sound)".
fn chord_from(chord: Chord, span: (usize, usize), music: Music) -> String {
    let sound = which_sound(chord, span, music);
    let sound = sound.strip_prefix(", ").map_or(String::new(), |sound| format!(" ({sound})"));
    format!("{} from {}{sound}", words::chord(chord), music.place(span.0))
}

/// Says which of a chord's notes sound over the slices given, where not all do: ", of its notes only G and D sound".
fn which_sound(chord: Chord, span: (usize, usize), music: Music) -> String {
    let sound = sounding(chord, span, music);
    let names: Vec<String> = sound.iter().copied().map(words::pitch).collect();
    match names.len() {
        n if n == chord.members().count() => String::new(),
        0 => ", none of its notes sounds there".to_string(),
        1 => format!(", of its notes only {} sounds there", names[0]),
        _ => format!(", of its notes only {} sound there", listed(&names)),
    }
}

/// The members of a chord that sound over the slices given, the last included.
pub fn sounding(chord: Chord, (from, until): (usize, usize), music: Music) -> Vec<Tpc> {
    let slices = &music.slices[from..=until.clamp(from, music.slices.len() - 1)];
    let sounds = |member: &Tpc| slices.iter().any(|slice| slice.notes.iter().any(|note| note.tpc == *member));
    chord.members().filter(sounds).collect()
}

/// Says which notes of a sign's chord lie outside the key held, with where each is first heard after the slices in which the
/// chord began, as the sign reads the notes up to a half note ahead: ", whose E♮, heard at m. 37, beat 1, lies outside C minor".
fn foreign(heard: &KeyHeard, music: Music) -> String {
    let outside = heard.chord.members().filter(|&member| !heard.held.is_scale_tone(member));
    let sounds_by_then = sounding(heard.chord, (heard.start, heard.slice), music);
    let said = outside.map(|member| {
        let name = pitch_against(member, heard.held);
        let ahead = first_ahead(heard.slice, |tpc| tpc == member, music);
        match (sounds_by_then.contains(&member), ahead) {
            (false, Some((_, at))) => format!("{name}, heard at {},", music.place(at)),
            _ => name,
        }
    });
    let said: Vec<String> = said.collect();
    if said.is_empty() {
        return String::new();
    }
    let lie = if said.len() == 1 { "lies" } else { "lie" };
    format!(", whose {} {lie} outside {}", listed(&said), words::key(heard.held))
}

/// The first note that `is_it` accepts from a slice up to a half note after it, with the slice where it sounds.
fn first_ahead(slice: usize, is_it: impl Fn(Tpc) -> bool, music: Music) -> Option<(Tpc, usize)> {
    let end = music.slices[slice].start + LOOK_AHEAD;
    let ahead = (slice..music.slices.len()).take_while(|&at| music.slices[at].start < end);
    let mut notes = ahead.flat_map(|at| music.slices[at].notes.iter().map(move |note| (note.tpc, at)));
    notes.find(|(tpc, _)| is_it(*tpc))
}

/// The keys an interpretation reads as held: the key established, then its local tonics.
pub fn keys_read(keys: &KeysHeld) -> impl Iterator<Item = Key> + '_ {
    keys.keys.iter().map(|stands| stands.key)
}

/// Describes the keys an interpretation holds and how each came into play: "G minor, the key: the G minor triad from m. 2, beat 1
/// follows the D major triad from m. 1, beat 3, its dominant, which settled the key (Caplin p. 62), with no other key possible".
pub fn keys_held(keys: &KeysHeld, music: Music) -> String {
    let said = |stands: &KeyStands| {
        let name = words::key(stands.key);
        let came = stands.came;
        let how = came.map(|came| established_by(&came, music));
        let how = how.map_or(String::new(), |(how, condition)| format!(": {how} {}", cited(&condition)));
        match (stands.stands, came) {
            (Stands::Opening, _) => {
                format!("{name}, one of the possible keys from the start, not yet settled by any sign")
            }
            (Stands::Local | Stands::AtCadence, _) => format!("{name}, also possible as a local key{how}"),
            (Stands::Established, Some(Came::Settled(..))) => format!("{name}, the key{how}"),
            (Stands::Established, _) => format!("{name}, the current key{how}"),
        }
    };
    let said: Vec<String> = keys.keys.iter().map(said).collect();
    match said.split_first() {
        Some((established, [])) => format!("{established}, with no other key possible"),
        Some((established, locals)) => format!("{established}, with {}", listed(locals)),
        None => words::key(keys.established),
    }
}

/// The step where the opening reading sharpened to the reading's key after its chord entered at slice `start`.
pub fn sharpened(record: &Record, music: Music, start: usize) -> Option<String> {
    let (clause, condition) = sharpened_clause(record, music, start)?;
    Some(line(&clause, &condition))
}

/// The keys still possible narrowing to the reading's key after its chord entered at slice `start`, as a clause with
/// its condition.
pub fn sharpened_clause(record: &Record, music: Music, start: usize) -> Option<(String, Condition)> {
    let key = record.target.reading.key;
    let is_it =
        |s: &&(usize, Key, Option<Came>)| s.1.tonic == key.tonic && s.0 > start && s.0 <= record.target.until;
    let &(at, settled, came) = record.settled.iter().find(is_it)?;
    let became = format!("{} became the key at {}", words::key(settled), music.place(at));
    Some(match came {
        Some(came) => {
            let (how, condition) = established_by(&came, music);
            (format!("{became}: {how}"), condition)
        }
        None => (became, stated(c::of_settle(None))),
    })
}
