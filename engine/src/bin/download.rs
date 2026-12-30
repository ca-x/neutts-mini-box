fn main() -> anyhow::Result<()> {
    println!("{}", netts_engine::models("ms", false)?);
    Ok(())
}
