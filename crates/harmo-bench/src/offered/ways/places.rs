//! What was found of each hypothesis, kept by its index. Hypotheses that share what was found are given one place in a list,
//! so that what many of them share is read once for all of them.

use super::{Answer, Direction, Exit, KeptLabel, Question, Side, SideFound, answer_past};
use harmo::engine::fast_hash::FastHashMap;
use harmo::engine::model::KeyHypothesisId;
use std::rc::Rc;

const PAGE: usize = 1 << 10;
const NONE: u32 = u32::MAX;

/// A number for each hypothesis that was given one. The hypotheses met at one time are stored near each other, so the
/// numbers are kept in pages, and only those with a number take up memory.
#[derive(Default)]
pub struct Places {
    pages: Vec<Option<Box<[u32; PAGE]>>>,
    /// Pages to use again.
    spare: Vec<Box<[u32; PAGE]>>,
}

impl Places {
    pub fn get(&self, hypothesis: KeyHypothesisId) -> Option<u32> {
        let at = hypothesis.0 as usize;
        let page = self.pages.get(at / PAGE)?.as_ref()?;
        Some(page[at % PAGE]).filter(|&number| number != NONE)
    }

    pub fn set(&mut self, hypothesis: KeyHypothesisId, number: u32) {
        let at = hypothesis.0 as usize;
        if self.pages.len() <= at / PAGE {
            self.pages.resize_with(at / PAGE + 1, || None);
        }
        let Places { pages, spare } = self;
        let page = pages[at / PAGE].get_or_insert_with(|| {
            let mut page = spare.pop().unwrap_or_else(|| Box::new([NONE; PAGE]));
            page.fill(NONE);
            page
        });
        page[at % PAGE] = number;
    }

    pub fn cleared(mut self) -> Places {
        self.spare.extend(self.pages.drain(..).flatten());
        self
    }
}

/// A list for each hypothesis, each list shared by the hypotheses given its place.
pub struct ListOf<T> {
    pub of: Places,
    /// The lists, each with who read it last (`read`).
    pub all: Vec<(Rc<[T]>, u32)>,
    /// Who reads now: a list is read once by each.
    pub reader: u32,
}

impl<T> Default for ListOf<T> {
    fn default() -> ListOf<T> {
        ListOf { of: Places::default(), all: Vec::new(), reader: 0 }
    }
}

impl<T> ListOf<T> {
    pub fn cleared(mut self) -> ListOf<T> {
        self.all.clear();
        ListOf { of: self.of.cleared(), reader: 0, ..self }
    }

    /// Keeps the list of a hypothesis, and returns its place.
    pub fn keep(&mut self, hypothesis: KeyHypothesisId, list: Rc<[T]>) -> u32 {
        self.all.push((list, 0));
        let place = self.all.len() as u32 - 1;
        self.of.set(hypothesis, place);
        place
    }

    /// Returns the list of a hypothesis, which must have been kept.
    pub fn known(&self, hypothesis: KeyHypothesisId) -> Rc<[T]> {
        self.all[self.of.get(hypothesis).expect("found before it is read") as usize].0.clone()
    }

    /// Returns the list of a hypothesis, which must have been kept, with its place, unless the reader has read it.
    pub fn read(&mut self, hypothesis: KeyHypothesisId) -> Option<(u32, Rc<[T]>)> {
        let place = self.of.get(hypothesis).expect("found before it is read");
        let (list, read_by) = &mut self.all[place as usize];
        (std::mem::replace(read_by, self.reader) != self.reader).then(|| (place, list.clone()))
    }
}

/// A list of sides with the answers they point to (`Side::answers`), so many for each.
#[derive(Clone, Copy)]
pub struct SidesOf<'s> {
    pub sides: &'s [Side],
    answers: &'s [Answer],
    /// How many questions are asked.
    count: usize,
}

impl<'s> SidesOf<'s> {
    pub fn answers(&self, side: &Side) -> &'s [Answer] {
        &self.answers[side.answers..side.answers + self.count]
    }

    /// Reports whether sides just found are the same, wherever their answers are kept.
    pub fn is_alike(&self, found: &Building) -> bool {
        let found = found.list();
        let is_alike = |(a, b): (&Side, &Side)| {
            (a.label, a.is_empty, a.first) == (b.label, b.is_empty, b.first)
                && self.answers(a) == found.answers(b)
        };
        self.sides.len() == found.sides.len() && self.sides.iter().zip(found.sides).all(is_alike)
    }
}

/// Sides as they are found, with their answers.
#[derive(Default)]
pub struct Building {
    pub sides: Vec<Side>,
    pub answers: Vec<Answer>,
    count: usize,
}

impl Building {
    fn list(&self) -> SidesOf<'_> {
        SidesOf { sides: &self.sides, answers: &self.answers, count: self.count }
    }

    /// Returns the side with the label, empty or not, which is added, with no answers, where there is none.
    pub fn at(&mut self, (label, is_empty): (KeptLabel, bool), first: Exit) -> SideFound<'_> {
        let found = self.sides.iter().position(|side| (side.label, side.is_empty) == (label, is_empty));
        let index = found.unwrap_or_else(|| {
            let answers = self.answers.len();
            self.answers.resize(answers + self.count, None);
            self.sides.push(Side { label, is_empty, first, answers });
            self.sides.len() - 1
        });
        let answers = self.sides[index].answers;
        SideFound { label, answers: &mut self.answers[answers..answers + self.count] }
    }
}

/// What is told of the sides of a hypothesis.
pub struct Told {
    /// Where the sides begin in `Sides::sides`, and how many there are.
    begin: u32,
    count: u32,
    /// The number of what they tell, which two lists share where they have the same labels and answer each question with the
    /// same frame, though on other ways.
    alike: u32,
    /// Whether a run is too short to fill a frame.
    pub has_empty: bool,
}

/// The frames that answer the questions, in their order.
pub type Frames = Rc<[Option<usize>]>;

/// What the ways that go on from a chord to the sides answer (`answer_past`), whatever that chord is.
#[derive(Default)]
struct Past {
    /// For each list of sides, the frame at which the chord before ends, and for each side the place of its answers in `all`.
    of: Vec<Option<(usize, Rc<[u32]>)>>,
    /// The answers, each kept once, with who read them last.
    all: Vec<(Frames, u32)>,
    places: FastHashMap<Frames, u32>,
}

/// The sides of each hypothesis.
#[derive(Default)]
pub struct Sides {
    pub of: Places,
    pub all: Vec<Told>,
    /// Every side kept, and the answers of each.
    sides: Vec<Side>,
    answers: Vec<Answer>,
    /// How many questions are asked.
    count: usize,
    /// Room to find sides in, to use again.
    pub building: Building,
    /// The numbers of what lists of sides tell (`Told::alike`).
    alike: FastHashMap<Box<[usize]>, u32>,
    /// For each of those numbers, who read a list that tells it last, where the chord goes on and where it doesn't.
    read_by: Vec<[u32; 2]>,
    pub reader: u32,
    /// For each label, by its number, who tried it last (`is_new_label`).
    tried_by: Vec<u32>,
    past: Past,
    /// Where `keep` writes what a list tells.
    written: Vec<usize>,
}

impl Sides {
    pub fn cleared(mut self) -> Sides {
        self.all.clear();
        self.sides.clear();
        self.answers.clear();
        self.alike.clear();
        self.read_by.clear();
        self.tried_by.clear();
        self.past.of.clear();
        self.past.all.clear();
        self.past.places.clear();
        Sides { of: self.of.cleared(), reader: 0, ..self }
    }

    /// Returns room to find sides in, which answer so many questions.
    pub fn building(&mut self, count: usize) -> Building {
        self.count = count;
        let mut building = Building { count, ..std::mem::take(&mut self.building) };
        building.sides.clear();
        building.answers.clear();
        building
    }

    /// Returns the list of sides at a place.
    pub fn list(&self, place: u32) -> SidesOf<'_> {
        let Told { begin, count, .. } = self.all[place as usize];
        let sides = &self.sides[begin as usize..(begin + count) as usize];
        SidesOf { sides, answers: &self.answers, count: self.count }
    }

    /// Keeps a list of sides, and returns its place.
    pub fn keep(&mut self, found: &Building) -> u32 {
        self.written.clear();
        let begin = self.sides.len() as u32;
        for side in &found.sides {
            let answers = self.answers.len();
            self.written.push((side.label.0.number as usize) << 1 | usize::from(side.is_empty));
            for answer in found.list().answers(side) {
                self.written.push(answer.map_or(0, |(at, _)| at.wrapping_add(2)));
                self.answers.push(*answer);
            }
            self.sides.push(Side { answers, ..*side });
        }
        let alike = match self.alike.get(&self.written[..]) {
            Some(&alike) => alike,
            None => {
                let number = self.read_by.len() as u32;
                self.alike.insert(self.written[..].into(), number);
                self.read_by.push([0; 2]);
                number
            }
        };
        let has_empty = found.sides.iter().any(|side| side.is_empty);
        self.all.push(Told { begin, count: found.sides.len() as u32, alike, has_empty });
        self.all.len() as u32 - 1
    }

    /// Returns the place of the sides of a hypothesis, which must have been kept, unless the reader has read some that tell
    /// the same where the chord goes on alike.
    pub fn read(&mut self, hypothesis: KeyHypothesisId, goes_on: bool) -> Option<u32> {
        let place = self.of.get(hypothesis).expect("found before it is read");
        let alike = self.all[place as usize].alike as usize;
        let read_by = &mut self.read_by[alike][usize::from(goes_on)];
        (std::mem::replace(read_by, self.reader) != self.reader).then_some(place)
    }

    /// Returns the place of the sides of a hypothesis beyond the chord's end as `read` does, and always where one is too short
    /// to fill a frame.
    pub fn read_or_empty(&mut self, hypothesis: KeyHypothesisId) -> Option<u32> {
        let place = self.of.get(hypothesis).expect("found before it is read");
        if self.all[place as usize].has_empty { Some(place) } else { self.read(hypothesis, false) }
    }

    /// Reports whether the reader meets a label for the first time.
    pub fn is_new_label(&mut self, label: KeptLabel) -> bool {
        let number = label.0.number as usize;
        if self.tried_by.len() <= number {
            self.tried_by.resize(number + 1, 0);
        }
        std::mem::replace(&mut self.tried_by[number], self.reader) != self.reader
    }

    /// Returns, for each side of the list at a place, where the answers of the ways to it from a chord that ends at the frame
    /// `near` are kept (`read_past`).
    pub fn past(
        &mut self,
        place: u32,
        near: usize,
        (questions, direction): (&[Question], Direction),
    ) -> Rc<[u32]> {
        let place = place as usize;
        let Past { of, all, places } = &mut self.past;
        if of.len() <= place {
            of.resize(self.all.len(), None);
        }
        if let Some((_, past)) = of[place].as_ref().filter(|(end, _)| *end == near) {
            return past.clone();
        }
        let Told { begin, count, .. } = self.all[place];
        let sides = &self.sides[begin as usize..(begin + count) as usize];
        let list = SidesOf { sides, answers: &self.answers, count: self.count };
        let past = sides.iter().map(|side| {
            let answers = questions.iter().zip(list.answers(side)).map(|(question, further)| {
                let further = further.map(|(at, _)| at);
                answer_past(question, (near, &side.label, side.is_empty), direction, further)
            });
            let answers: Frames = answers.collect();
            *places.entry(answers).or_insert_with_key(|answers| {
                all.push((answers.clone(), 0));
                all.len() as u32 - 1
            })
        });
        let past: Rc<[u32]> = past.collect();
        of[place] = Some((near, past.clone()));
        past
    }

    /// Returns the answers at a place, unless the reader has read them.
    pub fn read_past(&mut self, place: u32) -> Option<&Frames> {
        let (answers, read_by) = &mut self.past.all[place as usize];
        (std::mem::replace(read_by, self.reader) != self.reader).then_some(answers)
    }
}
