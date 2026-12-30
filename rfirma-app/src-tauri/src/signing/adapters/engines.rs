//! Adaptadores del puente y de los motores que la sede declara en `site/ports.rs` —filtrado, políticas y validación— sobre la librería nativa (ADR-0017).

use crate::signing::adapters::ffi::NativeBridge;
use crate::signing::adapters::isolate::Isolate;
use crate::signing::domain::bridge::{
    BridgeError, ExpandRequest, FilterRequest, Format, PostSignRequest, PreSignRequest,
    PreSignature, SignatureVerdict, ValidationRequest,
};
use crate::signing::domain::document_signatures::DocumentSignatures;
use crate::signing::domain::isolate_gone::IsolateGone;
use crate::signing::domain::VersionExtension;

use crate::signing::ports::{Bridge, PreviousSignaturesEngine, VersionExtensionEngine};
use crate::site::ports::{FilterEngine, PolicyEngine, ValidationEngine};

impl Bridge for NativeBridge {
    fn presign(&self, request: PreSignRequest<'_>) -> Result<PreSignature, BridgeError> {
        NativeBridge::presign(self, request)
    }

    fn postsign(&self, request: PostSignRequest<'_>) -> Result<Vec<u8>, BridgeError> {
        NativeBridge::postsign(self, request)
    }
}

impl FilterEngine for NativeBridge {
    fn select(
        &self,
        filter_properties: &str,
        certificates_b64: &str,
    ) -> Result<Vec<usize>, BridgeError> {
        self.filter_certificates(FilterRequest {
            filter_properties,
            certificates_b64,
        })
    }
}

impl PolicyEngine for NativeBridge {
    fn expand(
        &self,
        extra_params: &str,
        format: &str,
        signed_data_length: usize,
    ) -> Result<String, BridgeError> {
        self.expand_extra_params(ExpandRequest {
            extra_params,
            format,
            signed_data_length,
        })
    }
}

impl ValidationEngine for NativeBridge {
    fn verdict_of(
        &self,
        document_b64: &str,
        format: Format,
    ) -> Result<SignatureVerdict, BridgeError> {
        self.validate_signatures(ValidationRequest {
            document_b64,
            format,
            check_certificates: false,
        })
    }
}

impl PreviousSignaturesEngine for NativeBridge {
    fn previous_signatures(&self, document_b64: &str) -> Result<DocumentSignatures, BridgeError> {
        NativeBridge::previous_signatures(self, document_b64)
    }
}

impl VersionExtensionEngine for NativeBridge {
    fn version_extension(
        &self,
        previous_b64: &str,
        next_b64: &str,
    ) -> Result<VersionExtension, BridgeError> {
        NativeBridge::version_extension(self, previous_b64, next_b64)
    }
}

fn ran<T: Send + 'static>(
    outcome: Result<Result<T, BridgeError>, IsolateGone>,
) -> Result<T, BridgeError> {
    outcome.unwrap_or_else(|_| {
        Err(BridgeError::Failed(
            "el hilo del isolate ya no esta".to_owned(),
        ))
    })
}

impl FilterEngine for Isolate {
    fn select(
        &self,
        filter_properties: &str,
        certificates_b64: &str,
    ) -> Result<Vec<usize>, BridgeError> {
        let properties = filter_properties.to_owned();
        let certificates = certificates_b64.to_owned();
        ran(self.run(move |bridge| FilterEngine::select(bridge, &properties, &certificates)))?
    }
}

impl PolicyEngine for Isolate {
    fn expand(
        &self,
        extra_params: &str,
        format: &str,
        signed_data_length: usize,
    ) -> Result<String, BridgeError> {
        let declared = extra_params.to_owned();
        let format = format.to_owned();
        ran(self.run(move |bridge| {
            PolicyEngine::expand(bridge, &declared, &format, signed_data_length)
        }))?
    }
}

impl ValidationEngine for Isolate {
    fn verdict_of(
        &self,
        document_b64: &str,
        format: Format,
    ) -> Result<SignatureVerdict, BridgeError> {
        let document = document_b64.to_owned();
        ran(self.run(move |bridge| ValidationEngine::verdict_of(bridge, &document, format)))?
    }
}

impl PreviousSignaturesEngine for Isolate {
    fn previous_signatures(&self, document_b64: &str) -> Result<DocumentSignatures, BridgeError> {
        let document = document_b64.to_owned();
        ran(self
            .run(move |bridge| PreviousSignaturesEngine::previous_signatures(bridge, &document)))?
    }
}

impl VersionExtensionEngine for Isolate {
    fn version_extension(
        &self,
        previous_b64: &str,
        next_b64: &str,
    ) -> Result<VersionExtension, BridgeError> {
        let previous = previous_b64.to_owned();
        let next = next_b64.to_owned();
        ran(self.run(move |bridge| {
            VersionExtensionEngine::version_extension(bridge, &previous, &next)
        }))?
    }
}

#[cfg(test)]
mod tests;
