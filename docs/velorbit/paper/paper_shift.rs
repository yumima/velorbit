//! The synchronized shift sequence and start gears for the paper (R385, R386), from the same
//! `VirtualGears` the application shifts. Prints JSON.
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use orqwa_domain::bike::{Bike, FrontShifting};
use orqwa_physics::{VirtualGears, trainer_rollout};

fn teeth(g: &VirtualGears, gear: usize) -> String {
    let t = g.teeth(gear);
    format!("[{}, {}, {:.4}, {}]", t.chainring, t.cog, g.ratio(gear), gear + 1)
}

fn path(g: &VirtualGears, from: usize, harder: bool) -> String {
    let mut out = vec![teeth(g, from)];
    let mut ridden = from;
    while let Some(next) = g.synchronized_shift(ridden, harder) {
        out.push(teeth(g, next));
        ridden = next;
    }
    format!("[{}]", out.join(", "))
}

fn main() {
    let rollout = trainer_rollout(42, 18);
    let compact = VirtualGears::new(&Bike::default(), rollout);
    let rival = VirtualGears::new(
        &Bike {
            chainrings: vec![33, 46],
            cassette: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36],
            ..Bike::default()
        },
        rollout,
    );
    let easiest = 0;
    let hardest = compact.count() - 1;
    let modes: Vec<String> = FrontShifting::ALL
        .iter()
        .map(|&mode| {
            let g = VirtualGears::new(&Bike { shifting: mode, ..Bike::default() }, rollout);
            let at = |ring: u8, cog: u8| {
                (0..g.count())
                    .find(|&x| g.teeth(x).chainring == ring && g.teeth(x).cog == cog)
                    .unwrap()
            };
            let front = g.front_shift(at(50, 17), false).map_or("null".into(), |x| teeth(&g, x));
            let rear = g.rear_shift(at(50, 24), true).map_or("null".into(), |x| teeth(&g, x));
            format!("{{\"mode\": \"{}\", \"front_inward_from_50x17\": {front}, \"rear_easier_from_50x24\": {rear}}}", mode.name())
        })
        .collect();
    println!(
        "{{\"up\": {}, \"down\": {}, \"start_compact\": {}, \"start_rival\": {}, \"nearest_rival\": {}, \"modes\": [{}]}}",
        path(&compact, easiest, true),
        path(&compact, hardest, false),
        teeth(&compact, compact.neutral()),
        teeth(&rival, rival.neutral()),
        teeth(&rival, rival.nearest(rival.rollout())),
        modes.join(", ")
    );
}
