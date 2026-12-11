use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::compare_runs::experts::*;
use harmo_bench::compare_runs::frame_effect::Effect;
use harmo_bench::compare_runs::frame_effect::Group;
use harmo_bench::compare_runs::places::Place;
use harmo_bench::offered::lists::Offer;
use harmo_bench::practical::Category;
use std::collections::HashMap;

const C: Key = Key { tonic: 0, mode: Mode::Major };
const G: Key = Key { tonic: 1, mode: Mode::Major };

fn label(key: Key, root: i32) -> Label {
    Label::new(key, None, Chord::new(root, Quality::Major), root)
}

fn offer(label: Label) -> Offer {
    Offer { label, verdicts: [Category::Right; 3] }
}

fn place(before: Vec<Offer>, after: Vec<Offer>) -> Place {
    Place {
        piece: "p".into(),
        first: 0,
        length: 2,
        before,
        after,
        effects: vec![],
        group: Group::Neutral,
        kinds: vec![],
    }
}

#[test]
fn both_views_are_lost_when_one_of_them_goes() {
    let (v, i) = (label(C, 1), label(G, 1));
    let experts: ExpertLabels = HashMap::from([("p".into(), [vec![Some(v); 2], vec![Some(i); 2]])]);
    let views = views_at(&place(vec![offer(v), offer(i)], vec![offer(v)]), &experts).expect("a disagreement");
    assert_eq!((views.before, views.after, views.frames), ([true, true], [true, false], 2));
    assert!(views.both_lost() && !views.both_gained());
}

#[test]
fn agreeing_experts_give_no_views() {
    let v = label(C, 1);
    let experts: ExpertLabels = HashMap::from([("p".into(), [vec![Some(v); 2], vec![Some(v); 2]])]);
    assert_eq!(views_at(&place(vec![offer(v)], vec![]), &experts), None);
}

#[test]
fn effects_are_named_with_dashes() {
    assert_eq!(EffectFilter::parse("best-worse"), Ok(EffectFilter::Effect(Effect::BestWorse)));
    assert_eq!(EffectFilter::parse("both-views-lost"), Ok(EffectFilter::BothViewsLost));
    assert!(EffectFilter::parse("worse").is_err());
}
