//! Draws moving previews of single library entries, for looking at them: strips <folder> <kind:id>...
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    std::env::set_var("KEO_MODELS_DIR", format!("{}/none", a[0])); std::env::set_var("KEO_DATA_DIR", format!("{}/data", a[0]));
    for x in &a[1..] {
        let (k, id) = x.split_once(':').unwrap();
        match keo_studio_engine::library::picture(k, id, !matches!(k, "animation" | "element" | "scene")) { Ok(b) => std::fs::write(format!("{}/{}.img", a[0], x.replace(':', "_")), b).unwrap(), Err(e) => println!("{x}: {}", e.to_string().chars().take(500).collect::<String>()) }
    }
}
