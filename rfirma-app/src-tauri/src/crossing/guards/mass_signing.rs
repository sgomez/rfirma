//! Lo que cruza de la Firma masiva cuando la carpeta soltada y el destino son del portal, para la guarda de rutas (ADR-0011).

use std::path::Path;

use super::Serialised;

/// Ruta de prueba de una carpeta concedida por el portal, con subcarpetas dentro.
const A_PORTAL_FOLDER: &str = "/run/user/1000/doc/1e8b83b9/Contratos";

/// Ruta de prueba de la carpeta de destino concedida por el portal.
const A_PORTAL_DESTINATION: &str = "/run/user/1000/doc/5a1c02f7/Firmados";

/// Una carpeta del portal soltada en la Firma masiva y firmada hacia un destino del portal: la lista, el avance y el resultado.
pub(super) fn crossings_from_a_folder_of_the_portal() -> Vec<Serialised> {
    use crate::documents::application::documents::OpenedDocuments;
    use crate::documents::application::mass_signing::{dropped, MassSigningList};
    use crate::documents::application::tests::InMemoryFiles;
    use crate::documents::domain::mass_signing::{
        signed_one_by_one, DocumentOutcome, MassDocument, MassSigning, MassSigningSteps,
        StepFailure, WriteRefusal,
    };
    use crate::signing::adapters::views_mass_signing::{
        MassSigningDestinationView, MassSigningListView, MassSigningOutcomeView,
        MassSigningProgressView, MassSigningReportView,
    };
    use crate::signing::application::mass_signing::inspected;
    use crate::signing::application::tests::AnEngineThatReports;
    use crate::signing::domain::PageSet;

    struct SignsTheFirstAndFindsNoNameForTheRest(Vec<(usize, usize, DocumentOutcome)>);

    impl MassSigningSteps for SignsTheFirstAndFindsNoNameForTheRest {
        fn signed(&mut self, _document: &MassDocument) -> Result<Vec<u8>, StepFailure> {
            Ok(b"%PDF-firmado".to_vec())
        }

        fn write_new(&mut self, _path: &Path, _bytes: &[u8]) -> Result<(), WriteRefusal> {
            if self.0.is_empty() {
                Ok(())
            } else {
                Err(WriteRefusal::Taken)
            }
        }

        fn finished(&mut self, position: usize, total: usize, outcome: &DocumentOutcome) {
            self.0.push((position, total, outcome.clone()));
        }
    }

    let folder = Path::new(A_PORTAL_FOLDER);
    let destination = Path::new(A_PORTAL_DESTINATION);
    let files = InMemoryFiles::new()
        .with_folder(folder)
        .with_folder(folder.join("2024"))
        .with_file(folder.join("2024/contrato.pdf"), b"%PDF-1.7\n")
        .with_file(folder.join("2024/otro.pdf"), b"%PDF-1.7\n")
        .with_file(
            folder.join("cifrado.pdf"),
            b"%PDF-1.7\ntrailer\n<< /Encrypt 5 0 R >>\n%%EOF",
        )
        .with_file(folder.join("notas.txt"), b"no soy un PDF");
    let engine = AnEngineThatReports::default();
    let listed = dropped(
        &files,
        &OpenedDocuments::new(),
        &MassSigningList::default(),
        &[folder.to_path_buf()],
        &|bytes| inspected(bytes, &engine),
    )
    .expect("la lista admite la carpeta");
    let missing = crate::documents::application::documents::checked(
        &files,
        &crate::documents::domain::destination::DestinationFolder::at(destination),
    )
    .expect_err("el destino del portal no existe en este disco");
    let list = MassSigningListView::of(
        &listed,
        Some(&PageSet::written("-1").expect("se lee")),
        MassSigningDestinationView::of("Firmados", Some(missing.into()), 0),
    );

    let signing = MassSigning::of(
        listed
            .entries
            .iter()
            .map(|entry| entry.landing_in(destination, true))
            .collect(),
        listed.skipped,
    );
    let mut steps = SignsTheFirstAndFindsNoNameForTheRest(Vec::new());
    let report = signed_one_by_one(&signing, &mut steps).expect("la sesión se abre");
    let mut crossings = vec![
        Serialised::of("MassSigningDestinationView", &list.destination),
        Serialised::of("MassSigningListView", &list),
        Serialised::of(
            "MassSigningReportView",
            &MassSigningReportView::of(&report, &listed, destination),
        ),
    ];
    for row in &list.documents {
        crossings.push(Serialised::of("MassSigningRowView", row));
    }
    for (position, total, outcome) in steps.0 {
        crossings.push(Serialised::of(
            "MassSigningOutcomeView",
            &MassSigningOutcomeView::of(&outcome, &listed, destination),
        ));
        crossings.push(Serialised::of(
            "MassSigningProgressView",
            &MassSigningProgressView {
                position,
                total,
                outcome: MassSigningOutcomeView::of(&outcome, &listed, destination),
            },
        ));
    }
    crossings
}
