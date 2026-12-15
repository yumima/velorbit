# The physics paper

Source of *Simulating the Road on a Smart Trainer*, the paper on velo^orbit's ride physics,
virtual shifting, trainer calibration and simulation modes. It is published as
`velorbit/assets/velorbit-physics.pdf` on the project site.

- `build.py` writes the paper as one HTML file (MathML equations, SVG figures) from the JSON in
  `data/`. Chrome prints it to PDF.
- `paper_*.rs` are the data programs. Each prints JSON from the application's own code:

  | Program | Prints | What |
  |---|---|---|
  | `paper_data.rs` | `data.json` | speed against power and grade, the power breakdown, the gears, the exact mapping, calibration's Monte Carlo study, the shift transient |
  | `paper_bedoin.rs` | `bedoin.json` | the Bédoin climb per setup, sensitivity, the bikes' gears |
  | `paper_loop.rs` | `loop.json` | the Bédoin climb in a closed loop with a simulated FTMS trainer |
  | `paper_shift.rs` | `shift.json` | the synchronized shift sequence and the start gears |
  | `paper_learn.rs` | `learn.json` | learning an uncalibrated trainer's rollout while riding (R402) |
  | `paper_trim.rs` | `trim.json` | the brake trim (R405) in the closed loop, on trainers braking a share of what they are asked, and a rider's report of 180 W in 52 × 32 on 12 % |

- `data/loop_before.json` is `paper_loop.rs`'s output for velo^orbit 0.9.7 before R382
  (commit `bd6cc5c8`). The paper compares against it, and it cannot be made again from a later
  checkout.

## Building

The data programs run as examples of `orqwa-session`, in the dev container. Copy them in only
to run them, and remove them afterwards. From the repository root:

```sh
mkdir -p core/orqwa-session/examples
cp docs/velorbit/paper/paper_*.rs core/orqwa-session/examples/
cp /path/to/route.gpx route.gpx
scripts/dev.sh sh -c 'cd core && for p in data bedoin loop shift learn trim; do
  cargo run -q --release -p orqwa-session --example paper_$p -- ../route.gpx \
    > ../docs/velorbit/paper/data/$p.json; done'
rm -r core/orqwa-session/examples route.gpx
```

`route.gpx` is the Bédoin side of Mont Ventoux: the `route.gpx` inside the rider's prepared
course `bédoin-road-cycling.oqc` (21.05 km, 318 m to 1846 m). Only `paper_bedoin`,
`paper_loop` and `paper_trim` read it.

Then print the paper with Chrome on the host:

```sh
out=$(mktemp -d)
python3 docs/velorbit/paper/build.py docs/velorbit/paper/data "$PWD" "$out"
google-chrome --headless=new --no-sandbox --disable-gpu --no-pdf-header-footer \
  --print-to-pdf="$out/velorbit-physics.pdf" "file://$out/velorbit-physics.html"
```

The second argument is the repository: the paper takes two pictures from `docs/images/review/`.

## Keeping it current

Numbers in the text come from `data/` or from the code. When the physics changes, run the data
programs again, then read the paper for statements the new numbers no longer support. Table and
figure numbers are counted as the paper is built, but references to earlier ones are written in
the text and need checking.
