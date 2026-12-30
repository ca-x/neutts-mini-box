fn main() -> anyhow::Result<()> {
    println!("{}", neutts_engine::models("ms", false)?);
    Ok(())
}
