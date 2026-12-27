//! Reproducible, renderer-free balance probe. Run with --verbose to inspect the lanes.
use rift_arena::{Arena, Effect, Game, HZ, Mode, ROUND_TICKS, world::Block};

fn main() {
    let verbose = std::env::args().any(|a| a == "--verbose");
    let tactics = std::env::args().any(|a| a == "--tactics");
    let rounds = std::env::args().skip(1).find_map(|s| s.parse::<u32>().ok()).unwrap_or(3);
    let arena =
        std::env::args().find_map(|arg| Arena::ALL.into_iter().find(|a| a.path() == arg)).unwrap_or_default();
    println!("Matches on {}", arena.label());
    for mode in [Mode::Core, Mode::Flag] {
        let mut game = Game::on_map(mode, arena);
        for round in 1..=rounds {
            let start = std::time::Instant::now();
            let mut builds = 0;
            let (mut gear, mut buttons, mut stairs, mut ladders, mut saves) = (0, 0, 0, 0, 0);
            let mut dive_hits = 0;
            let mut steals = 0;
            let mut arrows = 0;
            let mut shells = 0;
            let mut seals = 0;
            let mut breaches = 0;
            for tick in 1..=ROUND_TICKS {
                game.step();
                for e in game.take_events() {
                    match e.kind {
                        Effect::Place => builds += 1,
                        Effect::Craft(r) if r.iron() > 0 => gear += 1,
                        Effect::Save => saves += 1,
                        Effect::DiveHit(_) => dive_hits += 1,
                        Effect::Steal => steals += 1,
                        Effect::Arrow => arrows += 1,
                        Effect::Launch => shells += 1,
                        Effect::Seal => seals += 1,
                        Effect::Breach => breaches += 1,
                        _ => (),
                    }
                }
                for edit in game.terrain.take_edits() {
                    match edit.1 {
                        Block::Button => buttons += 1,
                        Block::Stair(_) => stairs += 1,
                        Block::Ladder(_) => ladders += 1,
                        _ => (),
                    }
                }
                if tactics && tick % HZ == 0 && tick <= 30 * HZ && round == 1 {
                    print!("{mode:?} {:2} ", tick / HZ);
                    for p in &game.state.players {
                        if p.id == 0 || p.id == 1 || (tick > 8 * HZ && p.id / 2 != 2) {
                            continue;
                        }
                        print!(
                            "{}({:.1},{:.1},{:.1}){}:{} ",
                            p.id,
                            p.pos.x,
                            p.pos.y,
                            p.pos.z,
                            p.item_name(),
                            p.pack.iron
                        );
                    }
                    println!("B{buttons} S{stairs} L{ladders} W{saves}");
                }
                if verbose && tick % (HZ * 10) == 0 && round == 1 {
                    print!("{:?} {:3} {:?} {:?} ", mode, tick / HZ, game.state.scores, game.state.flags);
                    for p in &game.state.players {
                        print!(
                            "{}({:.0},{:.0},{:.0}){} ",
                            p.id,
                            p.pos.x,
                            p.pos.y,
                            p.pos.z,
                            if p.alive() { "" } else { "!" }
                        );
                    }
                    println!();
                }
                if game.state.ended.is_some() {
                    break;
                }
            }
            println!(
                "{mode:?} #{round}  {}s  {:?} {:?}  {} KOs, {builds} builds, {breaches} breaches, {seals} seals, {steals} steals, {arrows} arrows, {shells} shells, {gear} upgrades, {buttons} buttons, {stairs} stairs, {ladders} ladders, {saves} saves, {dive_hits} dive hits. Simulated in {:?}",
                game.state.tick / HZ,
                game.state.winner,
                game.state.scores,
                game.state.players.iter().map(|p| p.kills).sum::<u16>(),
                start.elapsed()
            );
            game.restart();
        }
    }
}
