fn main() -> anyhow::Result<()> {
    let path = dirs::data_local_dir()
        .ok_or_else(|| anyhow::anyhow!("storage"))?
        .join("app.inote.desktop");

    inote_mcp::run(path)
}
