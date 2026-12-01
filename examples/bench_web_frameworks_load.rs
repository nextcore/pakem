use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
enum Method {
    Get,
    Post,
}

async fn run_bench(
    client: reqwest::Client,
    label: &str,
    method: Method,
    url: &str,
    concurrency: usize,
    duration_secs: u64,
) {
    let ok_count = Arc::new(AtomicU64::new(0));
    let err_count = Arc::new(AtomicU64::new(0));
    let latencies = Arc::new(tokio::sync::Mutex::new(Vec::<u64>::with_capacity(120_000)));
    let deadline = Instant::now() + Duration::from_secs(duration_secs);

    let mut handles = Vec::with_capacity(concurrency);
    for _ in 0..concurrency {
        let client = client.clone();
        let url = url.to_string();
        let ok_count = ok_count.clone();
        let err_count = err_count.clone();
        let latencies = latencies.clone();
        handles.push(tokio::spawn(async move {
            let mut local_lats = Vec::with_capacity(4096);
            while Instant::now() < deadline {
                let t0 = Instant::now();
                let req = match method {
                    Method::Get => client.get(&url),
                    Method::Post => client.post(&url),
                };
                match req.send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let _ = resp.bytes().await;
                        ok_count.fetch_add(1, Ordering::Relaxed);
                        local_lats.push(t0.elapsed().as_micros() as u64);
                    }
                    _ => {
                        err_count.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            let mut guard = latencies.lock().await;
            guard.extend(local_lats);
        }));
    }

    let start = Instant::now();
    for h in handles {
        let _ = h.await;
    }
    let elapsed = start.elapsed().as_secs_f64();

    let ok = ok_count.load(Ordering::Relaxed);
    let err = err_count.load(Ordering::Relaxed);
    let rps = (ok as f64) / elapsed;

    let mut lats = latencies.lock().await;
    lats.sort_unstable();
    let p50 = lats.get(lats.len() / 2).copied().unwrap_or(0) as f64 / 1000.0;
    let p90 = lats.get((lats.len() * 90) / 100).copied().unwrap_or(0) as f64 / 1000.0;
    let p99 = lats.get((lats.len() * 99) / 100).copied().unwrap_or(0) as f64 / 1000.0;

    println!(
        "{:<16} | c={:<3} | {:>10.1} RPS | ok={:<7} err={:<3} | p50={:>5.2}ms p90={:>5.2}ms p99={:>6.2}ms",
        label, concurrency, rps, ok, err, p50, p90, p99
    );
}

#[tokio::main]
async fn main() {
    let concurrency: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(64);
    let duration: u64 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);

    let client = reqwest::Client::builder()
        .pool_max_idle_per_host(concurrency.max(64))
        .build()
        .expect("Failed to build reqwest client");

    // Warmup
    let _ = client.get("http://127.0.0.1:3000/").send().await;
    let _ = client.get("http://127.0.0.1:3000/user/42").send().await;
    let _ = client.post("http://127.0.0.1:3000/user").send().await;

    run_bench(client.clone(), "GET /", Method::Get, "http://127.0.0.1:3000/", concurrency, duration).await;
    run_bench(client.clone(), "GET /user/42", Method::Get, "http://127.0.0.1:3000/user/42", concurrency, duration).await;
    run_bench(client, "POST /user", Method::Post, "http://127.0.0.1:3000/user", concurrency, duration).await;
}
