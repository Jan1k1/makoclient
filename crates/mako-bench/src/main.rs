mod cpu;
mod gpu;
mod server;
mod sim;
mod terrain;

use std::process::Command;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const USAGE: &str = "usage: mako-bench [--cpu-only] [--frames N] [--radius R] [--size WxH] [--vsync] [--low-latency] [--scene hills|caves] [--no-occlusion] [--stream sync|queued] [--far CHUNKS]";

pub fn peak_rss_kb() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|kb| kb.parse().ok())
}

fn cpu_model() -> Option<String> {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("model name"))
        .map(|rest| rest.trim_start_matches([' ', '\t', ':']).to_string())
}

fn commit() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn parse_size(text: &str) -> Result<(u32, u32)> {
    let (w, h) = text
        .split_once('x')
        .context("size must look like 1280x720")?;
    Ok((w.parse()?, h.parse()?))
}

fn table(report: &Value) {
    let get = |v: &Value, key: &str| v[key].as_f64().unwrap_or(f64::NAN);
    let w = &report["world"];
    eprintln!("mako-bench  commit {}  {}", report["commit"], report["cpu"]);
    eprintln!(
        "world: radius {} ({} columns, {} sections), generated in {:.0} ms",
        w["radius"],
        w["columns"],
        w["sections"],
        get(w, "worldgen_ms")
    );
    let c = &report["cpu_part"];
    eprintln!("\nCPU (no GPU, {} threads)", c["threads"]);
    eprintln!(
        "  meshing, 1 thread : {:>9.1} ms total  {:>7.1} us/section  ({} sections, {} quads)",
        get(c, "mesh_single_thread_ms"),
        get(c, "mesh_single_thread_us_per_section"),
        c["sections"],
        c["quads"]
    );
    eprintln!(
        "  meshing, parallel : {:>9.1} ms total  {:>7.1} us/section",
        get(c, "mesh_parallel_ms"),
        get(c, "mesh_parallel_us_per_section")
    );
    eprintln!(
        "  chunk decode      : {:>9.1} ms total  {:>7.0} MB/s  {:>7.0} columns/s",
        get(c, "decode_ms"),
        get(c, "decode_mb_per_s"),
        get(c, "decode_columns_per_s")
    );
    let p = &report["sim_part"];
    eprintln!(
        "  walking player    : {:>9.0} ticks/s  {:>7.2} us/tick",
        get(p, "walk_ticks_per_s"),
        get(p, "walk_us_per_tick")
    );
    eprintln!(
        "  target pick       : {:>9.0} calls/s  {:>7.2} us/call  ({} entities)",
        get(p, "picks_per_s"),
        get(p, "pick_us_per_call"),
        p["pick_entities"]
    );
    let g = &report["gpu_part"];
    if let Some(error) = g["error"].as_str() {
        eprintln!("\nGPU part did not run: {error}");
        return;
    }
    if g.is_null() {
        return;
    }
    let s = &g["setup"];
    eprintln!(
        "\nGPU  {} ({}, {})  vsync {}  low latency {}  {}x{}",
        s["adapter"],
        s["backend"],
        s["device_type"],
        g["vsync"],
        g["low_latency"],
        g["resolution_end"][0],
        g["resolution_end"][1]
    );
    eprintln!("  frames            : {}", g["frames"]);
    eprintln!("  average FPS       : {:>9.1}", get(g, "avg_fps"));
    eprintln!(
        "  presented FPS     : {:>9.1}  (frames handed to the screen)",
        get(g, "presented_fps")
    );
    eprintln!("  1% low FPS        : {:>9.1}", get(g, "low_1pct_fps"));
    eprintln!("  0.1% low FPS      : {:>9.1}", get(g, "low_0_1pct_fps"));
    eprintln!(
        "  frame time        : {:>9.3} ms avg  {:.3} ms p99  {:.3} ms max",
        get(g, "frame_ms_avg"),
        get(g, "frame_ms_p99"),
        get(g, "frame_ms_max")
    );
    eprintln!(
        "  startup           : {:>9.0} ms to first frame (gpu init {:.0}, mesh {:.0}, upload {:.0})",
        get(g, "startup_to_first_frame_ms"),
        get(s, "gpu_init_ms"),
        get(s, "mesh_ms"),
        get(s, "upload_ms")
    );
    if let Some(steps) = g["avg_step_us"].as_object() {
        let line: Vec<String> = steps
            .iter()
            .map(|(name, us)| format!("{name} {:.0}", us.as_f64().unwrap_or(f64::NAN)))
            .collect();
        eprintln!("  CPU us per frame  : {}", line.join("  "));
    }
    eprintln!("  peak RSS          : {:>9.0} MB", get(g, "peak_rss_mb"));
    if let (Some(lod), false) = (g["lod"].as_object(), g["setup"]["lod"].is_null()) {
        eprintln!(
            "  far terrain       : {} chunks, settled in {:.0} ms wall, {} tiles built in {:.0} ms CPU, {:.1} MB on the GPU ({} resident tiles), {:.0} tiles / {:.0} triangles drawn per frame",
            g["setup"]["lod"]["chunks"],
            get(&g["setup"]["lod"], "settle_wall_ms"),
            lod["built_tiles"],
            lod["build_cpu_ms"].as_f64().unwrap_or(f64::NAN),
            lod["gpu_mb"].as_f64().unwrap_or(f64::NAN),
            lod["resident_tiles"],
            lod["avg_drawn_tiles"].as_f64().unwrap_or(f64::NAN),
            lod["avg_drawn_triangles"].as_f64().unwrap_or(f64::NAN),
        );
    }
    eprintln!(
        "  per frame         : {:.0} draw calls, {:.0} visible sections ({:.0} occluded), {:.0} quads",
        get(g, "avg_draw_calls"),
        get(g, "avg_visible_sections"),
        get(g, "avg_occluded_sections"),
        get(g, "avg_drawn_quads")
    );
}

const SERVE_USAGE: &str =
    "usage: mako-bench serve [--scene hills|caves] [--view N] [--port P] [--sweep-ticks N]";

fn serve(args: &[String]) -> Result<()> {
    let mut cfg = server::Config {
        scene: terrain::Scene::Hills,
        view: 8,
        port: 25599,
        sweep_ticks: 600,
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = || iter.next().context(SERVE_USAGE);
        match arg.as_str() {
            "--scene" => {
                cfg.scene = match value()?.as_str() {
                    "hills" => terrain::Scene::Hills,
                    "caves" => terrain::Scene::Caves,
                    _ => bail!("{SERVE_USAGE}"),
                }
            }
            "--view" => cfg.view = value()?.parse()?,
            "--port" => cfg.port = value()?.parse()?,
            "--sweep-ticks" => cfg.sweep_ticks = value()?.parse()?,
            _ => bail!("unknown argument {arg}\n{SERVE_USAGE}"),
        }
    }
    if cfg.view < 1 || cfg.sweep_ticks == 0 {
        bail!("{SERVE_USAGE}");
    }
    server::run(&cfg)
}

fn main() -> Result<()> {
    let started = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("serve") {
        return serve(&args[1..]);
    }
    let mut settings = gpu::Settings {
        frames: 3000,
        radius: 12,
        size: (1280, 720),
        vsync: false,
        low_latency: false,
        scene: terrain::Scene::Hills,
        occlusion: true,
        stream: gpu::Stream::Off,
        far: None,
    };
    let mut cpu_only = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = || iter.next().context(USAGE);
        match arg.as_str() {
            "--cpu-only" => cpu_only = true,
            "--vsync" => settings.vsync = true,
            "--low-latency" => settings.low_latency = true,
            "--stream" => {
                settings.stream = match value()?.as_str() {
                    "sync" => gpu::Stream::Sync,
                    "queued" => gpu::Stream::Queued,
                    _ => bail!("{USAGE}"),
                }
            }
            "--no-occlusion" => settings.occlusion = false,
            "--scene" => {
                settings.scene = match value()?.as_str() {
                    "hills" => terrain::Scene::Hills,
                    "caves" => terrain::Scene::Caves,
                    _ => bail!("{USAGE}"),
                }
            }
            "--far" => settings.far = Some(value()?.parse()?),
            "--frames" => settings.frames = value()?.parse()?,
            "--radius" => settings.radius = value()?.parse()?,
            "--size" => settings.size = parse_size(value()?)?,
            _ => bail!("unknown argument {arg}\n{USAGE}"),
        }
    }
    if settings.frames == 0 || settings.radius < 1 {
        bail!("{USAGE}");
    }

    let (world, positions, worldgen_ms) = gpu::world_for(&settings);
    let gpu_part = if cpu_only {
        Value::Null
    } else {
        gpu::run(&settings, &world, &positions, started)
            .unwrap_or_else(|error| json!({ "error": format!("{error:#}") }))
    };
    let cpu_part = cpu::run(&world, &positions)?;

    let report = json!({
        "commit": commit(),
        "cpu": cpu_model(),
        "session": std::env::var("XDG_SESSION_TYPE").ok(),
        "world": {
            "radius": settings.radius,
            "scene": settings.scene.name(),
            "columns": world.columns().count(),
            "sections": positions.len(),
            "worldgen_ms": worldgen_ms,
        },
        "cpu_part": cpu_part,
        "sim_part": sim::run(&world, settings.radius),
        "gpu_part": gpu_part,
        "peak_rss_mb_whole_process": peak_rss_kb().map(|kb| kb as f64 / 1024.0),
    });
    table(&report);
    println!("{report}");
    Ok(())
}
