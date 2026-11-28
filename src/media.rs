use std::{
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const IMAGES_DIRECTORY: &str = "data/images";

#[derive(Debug)]
pub enum MediaError {
    OrigemInvalida(PathBuf),
    ExtensaoInvalida(PathBuf),
    CaminhoGerenciadoInvalido,
    TimestampInvalido,
    CopiaELimpeza { copia: String, limpeza: String },
    Io(io::Error),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OrigemInvalida(path) => {
                write!(
                    f,
                    "Arquivo de origem inexistente ou inválido: {}",
                    path.display()
                )
            }
            Self::ExtensaoInvalida(path) => write!(
                f,
                "Extensão de imagem inválida para o arquivo: {}",
                path.display()
            ),
            Self::CaminhoGerenciadoInvalido => {
                write!(f, "O caminho não pertence ao diretório data/images")
            }
            Self::TimestampInvalido => write!(f, "Não foi possível gerar o nome da imagem"),
            Self::CopiaELimpeza { copia, limpeza } => {
                write!(
                    f,
                    "{copia}; também não foi possível limpar a cópia parcial: {limpeza}"
                )
            }
            Self::Io(error) => write!(f, "Erro ao manipular imagem: {error}"),
        }
    }
}

impl Error for MediaError {}

impl From<io::Error> for MediaError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn copiar_imagem_produto(
    produto_id: u64,
    caminho_origem: impl AsRef<Path>,
) -> Result<String, MediaError> {
    copiar_imagem_em(produto_id, caminho_origem, Path::new(IMAGES_DIRECTORY))
}

pub(crate) fn copiar_imagem_em(
    produto_id: u64,
    caminho_origem: impl AsRef<Path>,
    images_directory: &Path,
) -> Result<String, MediaError> {
    let caminho_origem = caminho_origem.as_ref();
    let metadata = match fs::metadata(caminho_origem) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(MediaError::OrigemInvalida(caminho_origem.to_path_buf()));
        }
        Err(error) => return Err(MediaError::Io(error)),
    };
    if !metadata.is_file() {
        return Err(MediaError::OrigemInvalida(caminho_origem.to_path_buf()));
    }

    let extensao = caminho_origem
        .extension()
        .and_then(|extensao| extensao.to_str())
        .filter(|extensao| {
            matches!(
                extensao.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
        .ok_or_else(|| MediaError::ExtensaoInvalida(caminho_origem.to_path_buf()))?;

    fs::create_dir_all(images_directory)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| MediaError::TimestampInvalido)?
        .as_nanos();

    let mut origem = File::open(caminho_origem)?;
    let mut timestamp = timestamp;
    let destino = loop {
        let filename = format!("product_{produto_id}_{timestamp}.{extensao}");
        let destino = images_directory.join(&filename);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destino)
        {
            Ok(mut arquivo) => {
                let resultado = io::copy(&mut origem, &mut arquivo).and_then(|_| arquivo.flush());
                if let Err(error) = resultado {
                    drop(arquivo);
                    return Err(limpar_copia_parcial(&destino, error));
                }
                break filename;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                timestamp = timestamp
                    .checked_add(1)
                    .ok_or(MediaError::TimestampInvalido)?;
            }
            Err(error) => return Err(MediaError::Io(error)),
        }
    };

    Ok(format!("{IMAGES_DIRECTORY}/{destino}"))
}

pub fn remover_imagem_produto(caminho_relativo: &str) -> Result<(), MediaError> {
    remover_imagem_em(caminho_relativo, Path::new(IMAGES_DIRECTORY))
}

pub(crate) fn remover_imagem_em(
    caminho_relativo: &str,
    images_directory: &Path,
) -> Result<(), MediaError> {
    let mut components = Path::new(caminho_relativo).components();
    let caminho_valido = matches!(components.next(), Some(Component::Normal(parte)) if parte == "data")
        && matches!(components.next(), Some(Component::Normal(parte)) if parte == "images")
        && matches!(components.next(), Some(Component::Normal(_)))
        && components.next().is_none();
    if !caminho_valido {
        return Err(MediaError::CaminhoGerenciadoInvalido);
    }

    let filename = Path::new(caminho_relativo)
        .file_name()
        .ok_or(MediaError::CaminhoGerenciadoInvalido)?;
    let images_directory = match images_directory.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(MediaError::Io(error)),
    };
    let destino = images_directory.join(filename);
    match fs::remove_file(destino) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(MediaError::Io(error)),
    }
}

fn limpar_copia_parcial(destino: &Path, erro_copia: io::Error) -> MediaError {
    match fs::remove_file(destino) {
        Ok(()) => MediaError::Io(erro_copia),
        Err(error) if error.kind() == io::ErrorKind::NotFound => MediaError::Io(erro_copia),
        Err(erro_limpeza) => MediaError::CopiaELimpeza {
            copia: erro_copia.to_string(),
            limpeza: erro_limpeza.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "projectcontrol-media-{timestamp}-{}",
                NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn copia_imagem_valida_para_diretorio_gerenciado() {
        let temp = TempDirectory::new();
        let source = temp.0.join("foto.JPG");
        fs::write(&source, b"conteudo de imagem de teste").unwrap();
        let images_directory = temp.0.join("data").join("images");

        let relative_path = copiar_imagem_em(42, &source, &images_directory).unwrap();
        let copied_path = images_directory.join(Path::new(&relative_path).file_name().unwrap());

        assert!(images_directory.is_dir());
        assert!(relative_path.starts_with("data/images/product_42_"));
        assert!(relative_path.ends_with(".JPG"));
        assert_eq!(
            fs::read(copied_path).unwrap(),
            b"conteudo de imagem de teste"
        );
    }

    #[test]
    fn rejeita_extensao_que_nao_seja_de_imagem() {
        let temp = TempDirectory::new();
        let source = temp.0.join("arquivo.txt");
        fs::write(&source, b"nao e imagem").unwrap();

        assert!(matches!(
            copiar_imagem_em(1, &source, &temp.0.join("data").join("images")),
            Err(MediaError::ExtensaoInvalida(_))
        ));
    }

    #[test]
    fn rejeita_origem_inexistente() {
        let temp = TempDirectory::new();

        assert!(matches!(
            copiar_imagem_em(
                1,
                temp.0.join("ausente.png"),
                &temp.0.join("data").join("images")
            ),
            Err(MediaError::OrigemInvalida(_))
        ));
    }

    #[test]
    fn nao_remove_caminho_fora_do_diretorio_gerenciado() {
        let temp = TempDirectory::new();
        let protected = temp.0.join("protegido.png");
        fs::write(&protected, b"preservar").unwrap();

        assert!(matches!(
            remover_imagem_em("../protegido.png", &temp.0.join("data").join("images")),
            Err(MediaError::CaminhoGerenciadoInvalido)
        ));
        assert!(protected.exists());
    }
}
