#!/usr/bin/env python3
"""Export synthetic screens in every language to target/localization; needs a GPU."""
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "target/localization"
CODES = "en de es fr it zh-Hans hi bn pt-BR id ru ja pcm mr vi te sw ha tr tl ta".split()
OUTPUT.mkdir(parents=True, exist_ok=True)
for code in CODES:
    for suite, test, variable in [
        ("main", "export_starlight_scenes", "RSING_SCENE_OUTPUT"),
        ("stats", "export_stats_scenes", "RSING_STATS_SCENES"),
    ]:
        env = dict(os.environ, RSING_SCENE_LANGUAGE=code, RSING_SCENE_FILTER="acceptance")
        env[variable] = str(OUTPUT / suite)
        with (OUTPUT / f"{suite}-{code}.log").open("w") as log:
            subprocess.run(["cargo", "test", "--release", "-p", "rsing-bin", test, "--", "--ignored", "--nocapture"], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
        print(suite, code, "complete", flush=True)
for prefix in ["language-", "loading-", "error-"]:
    env = dict(os.environ, RSING_MODEL_OUTPUT=str(OUTPUT / "canti"), RSING_MODEL_CLIP=prefix)
    with (OUTPUT / f"canti-{prefix}.log").open("w") as log:
        subprocess.run(["cargo", "test", "--release", "-p", "rsing-bin", "export_model_test_scenes", "--", "--ignored", "--nocapture"], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    print("canti", prefix, "complete", flush=True)
