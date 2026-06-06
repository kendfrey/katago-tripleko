# katago-tripleko

This is a demonstration of how to generate KataGo selfplay games ending in no result (triple ko, quadruple ko, etc.).

## How does it work?

Initially the no-result utility factor is set much higher than the win-loss utility factor, to encourage moves which are more likely to lead to a void game. As the estimated probability of a void game increases, the no-result utility factor is reduced relative to the win-loss utility factor to discourage moves which abandon a winning position in favour of a void game.

Another technique used is to grant more compute time to the side which is behind, to try to prevent one side from getting a clearly winning position.

## How do I run it?

1. Create a `.env` file to set the required environment variables, most importantly the paths to your local installation of KataGo. See `.env.example` for a template.
2. Run it using `cargo run`.
