use std::sync::atomic::AtomicUsize;
use std::sync::Barrier;
use std::time::Duration;

use super::*;

/// Un llavero que tarda en negar el permiso, como una ventana que alguien tiene que cerrar.
struct SlowRefusal(Arc<AtomicUsize>);

impl NamedSecrets for SlowRefusal {
    fn read(&self, _: &KeyringEntry) -> Result<Option<ProtectedSecret>, KeyringError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(300));
        Err(KeyringError::AccessDenied)
    }

    fn save(&self, _: &KeyringEntry, _: &ProtectedSecret) -> Result<(), KeyringError> {
        Err(KeyringError::AccessDenied)
    }

    fn forget(&self, _: &KeyringEntry) -> Result<(), KeyringError> {
        Err(KeyringError::AccessDenied)
    }
}

#[test]
fn whoever_waits_while_the_keyring_is_denied_does_not_open_another_window() {
    let folder = tempfile::tempdir().expect("hay directorio temporal");
    let file = folder.path().join("secrets.sealed");
    std::fs::write(&file, b"rfirma-secrets 1\nlo que sea").expect("se escribe");
    let windows = Arc::new(AtomicUsize::new(0));
    let counted = windows.clone();
    let secrets = sealed_in(
        file,
        Arc::new(move || Ok(Box::new(SlowRefusal(counted.clone())))),
    );
    let read = || {
        let entry = KeyringEntry::named("cualquiera");
        secrets()?.read(&entry)
    };
    let together = Barrier::new(4);

    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                together.wait();
                assert_eq!(read(), Err(KeyringError::AccessDenied));
            });
        }
    });
    assert_eq!(windows.load(Ordering::SeqCst), 1);

    assert_eq!(read(), Err(KeyringError::AccessDenied));
    assert_eq!(windows.load(Ordering::SeqCst), 2, "quien llega después sí");
}
