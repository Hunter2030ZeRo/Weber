// Exercise the same planner that bootstrap installs in Servo, without a JS runtime.
#[path = "../vendor/servo/components/script/weber_modules/plan.rs"]
mod plan;

const LIST: &str = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\no\np";
static SOURCE: [u8; 1024 * 1024] = [b' '; 1024 * 1024];

fn workers(list: &str, size: usize, cpus: usize) -> usize {
    plan::build(list, "a", |_| Some(&SOURCE[..size]), cpus).map_or(0, |plan| plan.workers)
}

#[test]
fn small_or_serial_batches_use_the_normal_compiler() {
    assert_eq!(workers("", 4096, 16), 0);
    assert_eq!(workers("a", SOURCE.len(), 16), 0);
    assert_eq!(workers("a\nb", 4095, 16), 0);
    assert_eq!(workers("a\nb", 4096, 16), 2);
    for cpus in 0..=2 {
        assert_eq!(workers(LIST, 256 * 1024, cpus), 0);
    }
}

#[test]
fn scales_with_work_and_leaves_one_cpu_for_the_host() {
    assert_eq!(workers(LIST, 1024, 16), 2);
    assert_eq!(workers(LIST, 32 * 1024, 16), 6);
    assert_eq!(workers(LIST, 256 * 1024, 16), 8);
    assert_eq!(workers(LIST, 256 * 1024, 5), 4);
    assert_eq!(workers("a\nb\nc", SOURCE.len(), 16), 3);
}

#[test]
fn one_large_module_cannot_keep_many_workers_busy() {
    let read = |path: &str| Some(&SOURCE[..if path == "a" { SOURCE.len() } else { 100 }]);
    assert!(plan::build(LIST, "a", read, 32).is_none());
}

#[test]
fn counts_only_usable_modules_and_prioritizes_the_first_import() -> Result<(), &'static str> {
    let read = |path: &str| match path {
        "missing" => None,
        "invalid" => Some(&b"\xff"[..]),
        _ => Some(&SOURCE[..]),
    };
    let list = "a\nb\na\nmissing\ninvalid\nc\nb\n";
    let plan = plan::build(list, "c", read, 16).ok_or("expected a parallel batch")?;
    let paths: Vec<_> = plan.modules.iter().map(|&(path, _)| path).collect();
    assert_eq!(paths, ["c", "a", "b"]);
    assert_eq!(plan.workers, 3);
    assert!(plan::build(list, "missing", read, 16).is_none());
    Ok(())
}

#[test]
fn respects_module_and_byte_limits() {
    let mut list = String::from("a\n");
    for index in 1..64 {
        list.push_str(&format!("{index}\n"));
    }
    assert_eq!(workers(&list, 128 * 1024, 16), 9);
    assert_eq!(workers(&list, 128 * 1024 + 1, 16), 0);
    list.push_str("extra\n");
    assert_eq!(workers(&list, 4096, 16), 0);
}
