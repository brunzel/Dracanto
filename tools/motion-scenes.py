#!/usr/bin/env python3
"""Export a finite synthetic motion matrix, with original Cargo logs and exit codes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--cases', default='focus,modal,carousel,stage,countdown,run-up,pause,gameplay,results4,canti')
p.add_argument('--modes', default='normal,vivid')
p.add_argument('--languages', default='en,de')
p.add_argument('--sizes', default='1280x720,1920x1080,2560x1440')
p.add_argument('--theme', default='starlight')
p.add_argument('--players', type=int, default=4, help='Gameplay singer count (1-4)')
p.add_argument('--output', type=Path, default=ROOT / 'target/stage-motion/scenes')
p.add_argument('--debug', action='store_true', help='Use the debug test binary for quick visual checks')
a = p.parse_args()
a.output = a.output.resolve()
a.output.mkdir(parents=True, exist_ok=True)
revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
dirty = bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True).strip())
source_hash = hashlib.sha256()
for source in sorted((ROOT / 'crates').rglob('*.rs')) + sorted((ROOT / 'crates').rglob('*.wgsl')):
    source_hash.update(str(source.relative_to(ROOT)).encode())
    source_hash.update(source.read_bytes())

command = ['cargo', 'test'] + ([] if a.debug else ['--release']) + ['-p', 'rsing-bin', 'export_motion_scenes', '--', '--ignored', '--nocapture']
runs = []
for case in a.cases.split(','):
    for mode in a.modes.split(','):
        for language in a.languages.split(','):
            env = dict(os.environ, RSING_MOTION_CASE=case, RSING_MOTION_MODE=mode, RSING_SCENE_LANGUAGE=language, RSING_MOTION_SIZES=a.sizes, RSING_MOTION_THEME=a.theme, RSING_SCENE_PLAYERS=str(a.players), RSING_MOTION_OUTPUT=str(a.output))
            log = a.output / f'{case}-{mode}-{language}.log'
            with log.open('w', encoding='utf-8') as stream:
                result = subprocess.run(command, cwd=ROOT, env=env, stdout=stream, stderr=subprocess.STDOUT)
            runs.append(dict(case=case, mode=mode, language=language, log=str(log), exit_code=result.returncode))
            print(f'{case}/{mode}/{language}: exit {result.returncode}', flush=True)
            if result.returncode:
                (a.output / 'runs.json').write_text(json.dumps(runs, indent=2), encoding='utf-8')
                sys.exit(result.returncode)
frames = [json.loads(line) for f in sorted(a.output.glob('*.jsonl')) for line in f.read_text(encoding='utf-8').splitlines()]
(a.output / 'manifest.json').write_text(json.dumps(dict(base_revision=revision, source_sha256=source_hash.hexdigest(), dirty=dirty, theme=a.theme, runs=runs, frames=frames, timing_scope='CPU preparation/submission of sparse deterministic export frames; excludes GPU readback. Not a steady-state frame percentile benchmark.'), indent=2, ensure_ascii=False), encoding='utf-8')
print(f'{len(frames)} frames; {a.output / "manifest.json"}', flush=True)
