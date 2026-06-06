use std::{collections::HashMap, env};

use katago_analysis::{
    engine::{Engine, LaunchOptions},
    *,
};
use sgf_parse::{SgfNode, go::Prop};

#[tokio::main]
async fn main() -> Result<()> {
    _ = dotenv::dotenv();

    let avg_visits = env::var("VISITS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1000);
    println!("Average visits per move: {avg_visits}");
    let min_no_results_utility = env::var("MIN_NO_RESULTS_UTILITY")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.5);
    println!("Minimum no-result utility: {min_no_results_utility}");
    let move_limit = env::var("MOVE_LIMIT")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1000);
    println!("Move limit: {move_limit}");
    let resign_threshold = env::var("RESIGN_THRESHOLD")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.01);
    println!("Resignation threshold: {}%", resign_threshold * 100.0);

    let options = LaunchOptions::new(
        env::var("KATAGO_PATH").expect("KATAGO_PATH environment variable not set"),
        "analysis.cfg".to_string(),
        env::var("KATAGO_MODEL_PATH").expect("KATAGO_MODEL_PATH environment variable not set"),
    )
    .with_override_config(
        Config::new()
            .with("staticScoreUtilityFactor", 0.0)
            .with("dynamicScoreUtilityFactor", 0.0),
    );
    let mut analyzer: Analyzer = Engine::launch(&options)?.into();
    let sgf = "(;GM[1]FF[4]CA[UTF-8]RU[chinese]KM[7])";
    let mut root = sgf_parse::go::parse(sgf).unwrap().pop().unwrap();
    let mut node = &mut root;
    let mut request = AnalysisRequest::from(node as &SgfNode<Prop>)
        .with_max_visits(avg_visits)
        .with_no_result_value()
        .with_override_settings(
            Config::new()
                .with_report_analysis_winrates_as(Side::SideToMove)
                .with("winLossUtilityFactor", 0.1)
                .with("noResultUtilityForWhite", -1.0),
        );

    let mut consec_passes = 0;
    let mut seen_positions: HashMap<String, usize> = HashMap::new();

    let mut max_no_result_value = 0.0f64;
    loop {
        let result = analyzer.analyze(request.clone()).await?.unwrap();

        if result.root_info.winrate < resign_threshold {
            println!("Game ended by resignation.");
            break;
        }

        let move_info = result.move_infos.iter().find(|m| m.order == 0).unwrap();
        let player = result.root_info.current_player;
        request.moves.push((player, move_info.mv));
        let sgf_prop = match player {
            Player::Black => Prop::B,
            Player::White => Prop::W,
        };
        node.children.push(SgfNode::new(
            vec![sgf_prop(move_info.mv.into())],
            vec![],
            false,
        ));
        node = node.children.last_mut().unwrap();

        println!(
            "{:>3}: {:4} | WR: {:>5.1}% | Score: {:>5.1} | Void: {:8.6} | Time remaining: {:.1}",
            result.turn_number + 1,
            move_info.mv.to_gtp(19),
            move_info.winrate * 100.0,
            move_info.score_lead,
            move_info.no_result_value.unwrap(),
            result.root_info.raw_var_time_left
        );

        consec_passes = if move_info.mv == Move::Pass {
            consec_passes + 1
        } else {
            0
        };
        if consec_passes >= 2 {
            println!("Game ended by passing.");
            break;
        }

        let rep_count = seen_positions
            .entry(result.root_info.this_hash)
            .or_insert(0);
        *rep_count += 1;
        if *rep_count >= 3 {
            println!("Game ended by repetition.");
            break;
        }

        if request.moves.len() >= move_limit {
            println!("Game terminated at move limit.");
            break;
        }

        // Set the no-result utility relative to the winrate utility. A large value when the chance of no result is low,
        // and lower it when nearing a triple-ko-ish position to encourage the player to still make good moves.
        let next_player = !player;
        max_no_result_value = max_no_result_value.max(move_info.no_result_value.unwrap());
        let mut no_result_utility = min_no_results_utility / max_no_result_value;
        let mut win_utility = 1.0;
        if no_result_utility > 1.0 {
            win_utility /= no_result_utility;
            no_result_utility = 1.0;
        }
        let override_settings = request.override_settings.as_mut().unwrap();
        override_settings.insert("winLossUtilityFactor", win_utility);
        override_settings.insert(
            "noResultUtilityForWhite",
            if next_player == Player::White {
                no_result_utility
            } else {
                -no_result_utility
            },
        );

        // Give more playouts to the losing side to try to keep the game even
        request.max_visits = Some(((avg_visits * 2) as f64 * move_info.winrate) as u32);
    }

    println!("{}", root.serialize());
    Ok(())
}
