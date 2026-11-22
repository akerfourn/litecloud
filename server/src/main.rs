use std::{env, error::Error, io, process::ExitCode};

use litecloud_server::{
    AppState, app,
    cli::{Arguments, Command},
    config::Config,
};
use tokio::{net::TcpListener, runtime::Builder};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    match run_cli() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "{}",
                litecloud_server::language::localized(&error.to_string())
            );
            ExitCode::FAILURE
        }
    }
}

fn run_cli() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse_localized();
    arguments.lang.configure_cli();
    let filter = match env::var("RUST_LOG") {
        Ok(value) => EnvFilter::try_new(value)?,
        Err(env::VarError::NotPresent) => EnvFilter::new("litecloud_server=info"),
        Err(error) => return Err(error.into()),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    let runtime = Builder::new_current_thread()
        .max_blocking_threads(4)
        .enable_all()
        .build()?;

    runtime.block_on(async move {
        let command = arguments.command.unwrap_or(Command::Serve);
        match command {
            Command::Backup { command } => litecloud_server::cli::run_backup(command)
                .await
                .map_err(Box::<dyn Error>::from),
            Command::Migration { command } => litecloud_server::cli::run_migration(command)
                .await
                .map_err(Box::<dyn Error>::from),
            command => {
                let state = AppState::open(Config::from_env()?)?;
                match command {
                    Command::Serve => run(state).await.map_err(Box::<dyn Error>::from),
                    command => litecloud_server::cli::run(state, command)
                        .await
                        .map_err(Box::<dyn Error>::from),
                }
            }
        }
    })?;
    Ok(())
}

async fn run(state: AppState) -> io::Result<()> {
    if let Some(path) = &state.config.web_dir {
        let index_path = path.join("index.html");
        let metadata = tokio::fs::metadata(&index_path).await.map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "cannot read {}: {error}; build the frontend and check LITECLOUD_WEB_DIR",
                    index_path.display()
                ),
            )
        })?;
        if !metadata.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "LITECLOUD_WEB_DIR must contain an index.html file",
            ));
        }
    }

    let listener = TcpListener::bind(state.config.listen_addr).await?;
    info!(address = %listener.local_addr()?, "LiteCloud listening");

    let folder_sizes = state.start_folder_sizes();
    let result = axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await;
    folder_sizes.abort();
    let _ = folder_sizes.await;
    result
}

async fn shutdown_signal() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            error!(%error, "failed to listen for Ctrl+C; shutting down");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};

        match signal(SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                error!(%error, "failed to listen for SIGTERM; shutting down");
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
    info!("shutdown requested");
}
