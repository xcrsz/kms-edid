use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

mod drm;
mod edid;
mod loaderconf;

#[derive(Parser, Debug)]
#[command(name = "kms-edid")]
#[command(about = "Read EDID from DRM connectors without X, optionally install and configure loader.conf")]
struct Cli {
    /// DRM device path
    #[arg(long, default_value = "/dev/dri/card0")]
    device: String,

    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// List connectors and show whether EDID is available
    List,

    /// Dump EDID to a file
    Dump {
        /// Connector name, example: HDMI-A-1, DP-1, eDP-1
        #[arg(long)]
        output: Option<String>,

        /// Automatically choose a connector (prefers HDMI when possible)
        #[arg(long)]
        auto: bool,

        /// Dump EDID for all connected outputs
        #[arg(long)]
        all: bool,

        /// Output directory used with --all (default: current directory)
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Output file path for single dump
        #[arg(long)]
        out: Option<PathBuf>,
    },

    /// Print a human readable summary of EDID for one or more connectors
    Report {
        /// Connector name
        #[arg(long)]
        output: Option<String>,

        /// Automatically choose a connector
        #[arg(long)]
        auto: bool,

        /// Report for all connected outputs
        #[arg(long)]
        all: bool,
    },

    /// Install EDID into /boot/modules/edid and update /boot/loader.conf
    Apply {
        /// Connector name. If omitted and --auto is set, auto select.
        #[arg(long)]
        output: Option<String>,

        /// Automatically choose a connector
        #[arg(long)]
        auto: bool,

        /// Source EDID file to install. If omitted, reads EDID from DRM and installs that.
        #[arg(long)]
        edid: Option<PathBuf>,

        /// Destination directory for installed EDID files
        #[arg(long, default_value = "/boot/modules/edid")]
        outdir: PathBuf,

        /// loader.conf path
        #[arg(long, default_value = "/boot/loader.conf")]
        loaderconf: PathBuf,
    },

    /// Remove the line added by this tool from loader.conf (keeps backups)
    Revert {
        /// loader.conf path
        #[arg(long, default_value = "/boot/loader.conf")]
        loaderconf: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.cmd {
        Commands::List => cmd_list(&cli.device),
        Commands::Dump { output, auto, all, dir, out } => cmd_dump(&cli.device, output, auto, all, dir, out),
        Commands::Report { output, auto, all } => cmd_report(&cli.device, output, auto, all),
        Commands::Apply { output, auto, edid: edid_path, outdir, loaderconf } => {
            cmd_apply(&cli.device, output, auto, edid_path, outdir, loaderconf)
        }
        Commands::Revert { loaderconf } => {
            loaderconf::revert_loaderconf(&loaderconf)?;
            println!("Reverted loader.conf changes (if present).");
            Ok(())
        }
    }
}

fn cmd_list(dev: &str) -> Result<()> {
    let card = drm::Card::open(dev)?;
    let conns = card.connectors()?;

    if conns.is_empty() {
        return Err(anyhow!("No connectors found on {dev}. Is KMS loaded and /dev/dri available?"));
    }

    println!("Device: {dev}");
    println!("Connectors:");
    for c in conns {
        let status = if c.connected { "connected" } else { "disconnected" };
        let edid = if c.edid_available { "edid:yes" } else { "edid:no" };
        let modes = format!("modes:{}", c.mode_count);
        println!("  {:<12} {:<12} {:<9} {}", c.name, status, edid, modes);
    }
    Ok(())
}

fn cmd_dump(
    dev: &str,
    output: Option<String>,
    auto: bool,
    all: bool,
    dir: Option<PathBuf>,
    out: Option<PathBuf>,
) -> Result<()> {
    let card = drm::Card::open(dev)?;
    let conns = card.connectors()?;

    if all {
        let base = dir.unwrap_or_else(|| PathBuf::from("."));
        fs::create_dir_all(&base).with_context(|| format!("Failed to create {}", base.display()))?;

        let mut dumped = 0usize;
        for c in conns.iter().filter(|c| c.connected) {
            let edid_bytes = match card.read_edid(&c.name)? {
                Some(b) => b,
                None => continue,
            };
            let path = base.join(format!("{}.bin", c.name));
            fs::write(&path, &edid_bytes).with_context(|| format!("Failed to write {}", path.display()))?;
            println!("Wrote EDID: {} ({} bytes)", path.display(), edid_bytes.len());
            dumped += 1;
        }

        if dumped == 0 {
            return Err(anyhow!("No EDID blobs available to dump. Check permissions and KMS state."));
        }
        Ok(())
    } else {
        let chosen = choose_connector(&conns, output, auto)?;
        let edid_bytes = card.read_edid(&chosen.name)?.context("EDID not available for that connector")?;

        let out_path = out.unwrap_or_else(|| PathBuf::from(format!("{}.bin", chosen.name)));
        fs::write(&out_path, &edid_bytes).with_context(|| format!("Failed to write {}", out_path.display()))?;

        println!("Wrote EDID: {}", out_path.display());
        println!("Connector: {}", chosen.name);
        println!("Bytes: {}", edid_bytes.len());
        Ok(())
    }
}

fn cmd_report(dev: &str, output: Option<String>, auto: bool, all: bool) -> Result<()> {
    let card = drm::Card::open(dev)?;
    let conns = card.connectors()?;

    if all {
        let mut any = false;
        for c in conns.iter().filter(|c| c.connected) {
            let edid_bytes = match card.read_edid(&c.name)? {
                Some(b) => b,
                None => continue,
            };
            any = true;
            println!("Connector: {}", c.name);
            match edid::parse_summary(&edid_bytes) {
                Ok(s) => {
                    println!("  Manufacturer: {}", s.manufacturer);
                    println!("  Product code: {}", s.product_code);
                    println!("  Serial: {}", s.serial);
                    println!("  EDID version: {}.{}", s.edid_version_major, s.edid_version_minor);
                    if let Some((w, h)) = s.preferred_resolution {
                        println!("  Preferred mode: {}x{}", w, h);
                    } else {
                        println!("  Preferred mode: unknown");
                    }
                }
                Err(e) => println!("  EDID parse error: {}", e),
            }
            println!();
        }
        if !any {
            return Err(anyhow!("No EDID available to report."));
        }
        Ok(())
    } else {
        let chosen = choose_connector(&conns, output, auto)?;
        let edid_bytes = card.read_edid(&chosen.name)?.context("EDID not available for that connector")?;
        let s = edid::parse_summary(&edid_bytes)?;
        println!("Connector: {}", chosen.name);
        println!("  Manufacturer: {}", s.manufacturer);
        println!("  Product code: {}", s.product_code);
        println!("  Serial: {}", s.serial);
        println!("  EDID version: {}.{}", s.edid_version_major, s.edid_version_minor);
        if let Some((w, h)) = s.preferred_resolution {
            println!("  Preferred mode: {}x{}", w, h);
        } else {
            println!("  Preferred mode: unknown");
        }
        Ok(())
    }
}

fn cmd_apply(
    dev: &str,
    output: Option<String>,
    auto: bool,
    edid_path: Option<PathBuf>,
    outdir: PathBuf,
    loaderconf_path: PathBuf,
) -> Result<()> {
    let card = drm::Card::open(dev)?;
    let conns = card.connectors()?;
    let chosen = choose_connector(&conns, output, auto)?;

    let edid_bytes = if let Some(p) = edid_path {
        fs::read(&p).with_context(|| format!("Failed to read EDID file {}", p.display()))?
    } else {
        card.read_edid(&chosen.name)?.context("EDID not available for selected connector")?
    };

    fs::create_dir_all(&outdir).with_context(|| format!("Failed to create {}", outdir.display()))?;
    let dest = outdir.join(format!("{}.bin", chosen.name));
    fs::write(&dest, &edid_bytes).with_context(|| format!("Failed to write {}", dest.display()))?;

    let line = format!("drm_kms_helper.edid_firmware={}:edid/{}.bin", chosen.name, chosen.name);
    loaderconf::apply_loaderconf(&loaderconf_path, &line)?;

    println!("Installed EDID: {}", dest.display());
    println!("Updated loader.conf: {}", loaderconf_path.display());
    println!("Added line: {}", line);
    println!("Next: reboot");
    Ok(())
}

fn choose_connector(conns: &[drm::ConnectorInfo], output: Option<String>, auto: bool) -> Result<drm::ConnectorInfo> {
    if let Some(name) = output {
        return conns
            .iter()
            .find(|c| c.name == name)
            .cloned()
            .ok_or_else(|| anyhow!("Unknown connector: {name}. Use `kms-edid list` to see names."));
    }
    if auto {
        if let Some(c) = drm::auto_select(conns) {
            return Ok(c.clone());
        }
        return Err(anyhow!("Auto selection failed. Use --output NAME."));
    }
    Err(anyhow!("No connector chosen. Use --auto or --output NAME."))
}
