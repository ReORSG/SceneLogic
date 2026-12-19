use std::collections::{BTreeMap, BTreeSet};

const STRUCTURE_FORMAT: &[u8] = b"structure-model-v1";
const DERIVED_FORMAT: &[u8] = b"scene-derived-v1";
pub type Digest = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FingerprintError {
    MissingInput,
    InvalidLabel,
    TooLarge,
}

/// Stream the existing structure-model-v1 preimage in declared input order.
pub fn write_structure(
    adapter: &str,
    inputs: &[(&str, &[u8])],
    mut write: impl FnMut(&[u8]),
) -> Result<(), FingerprintError> {
    write_structure_parts(
        adapter,
        inputs
            .iter()
            .map(|&(label, bytes)| (label, bytes.len(), bytes)),
        |part| match part {
            StructurePart::Header(bytes) | StructurePart::Payload(bytes) => write(bytes),
        },
    )
}

pub enum StructurePart<'a, B> {
    Header(&'a [u8]),
    Payload(B),
}

/// Length of the framed byte stream, before allocating a caller-owned buffer.
pub fn structure_size(
    adapter: &str,
    fields: impl ExactSizeIterator<Item = (usize, usize)>,
) -> Result<usize, FingerprintError> {
    if adapter.is_empty() || fields.len() == 0 {
        return Err(FingerprintError::MissingInput);
    }
    u32::try_from(fields.len()).map_err(|_| FingerprintError::TooLarge)?;
    // The fixed framing consumes a u64 adapter length and a u32 count.
    // Each input adds two u64 lengths before the raw label and payload bytes.
    let overhead = STRUCTURE_FORMAT
        .len()
        .checked_add(12)
        .and_then(|size| size.checked_add(adapter.len()));
    fields
        .fold(overhead, |size, (label, payload)| {
            size.and_then(|size| {
                size.checked_add(16)?
                    .checked_add(label)?
                    .checked_add(payload)
            })
        })
        .ok_or(FingerprintError::TooLarge)
}

/// Frame payloads held by the caller, such as browser typed arrays.
pub fn write_structure_parts<'a, B>(
    adapter: &str,
    inputs: impl ExactSizeIterator<Item = (&'a str, usize, B)> + Clone,
    mut write: impl FnMut(StructurePart<'_, B>),
) -> Result<(), FingerprintError> {
    let count = u32::try_from(inputs.len()).map_err(|_| FingerprintError::TooLarge)?;
    if adapter.is_empty() || count == 0 {
        return Err(FingerprintError::MissingInput);
    }
    let mut labels = BTreeSet::new();
    if inputs
        .clone()
        .any(|(label, _, _)| label.is_empty() || !labels.insert(label))
    {
        return Err(FingerprintError::InvalidLabel);
    }
    write(StructurePart::Header(STRUCTURE_FORMAT));
    field(
        &mut |bytes| write(StructurePart::Header(bytes)),
        adapter.as_bytes(),
    );
    write(StructurePart::Header(&count.to_be_bytes()));
    for (label, size, payload) in inputs {
        field(
            &mut |bytes| write(StructurePart::Header(bytes)),
            label.as_bytes(),
        );
        write(StructurePart::Header(&(size as u64).to_be_bytes()));
        write(StructurePart::Payload(payload));
    }
    Ok(())
}

fn field(write: &mut impl FnMut(&[u8]), bytes: &[u8]) {
    // Fields are encoded as u64 big-endian lengths followed by their raw bytes.
    write(&(bytes.len() as u64).to_be_bytes());
    write(bytes);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivedKind {
    Pose,
    Atlas,
    Crop,
    Text,
}

impl DerivedKind {
    fn tag(self) -> &'static [u8] {
        match self {
            Self::Pose => b"pose",
            Self::Atlas => b"atlas",
            Self::Crop => b"crop",
            Self::Text => b"text",
        }
    }
}

pub struct DerivedInput<'a> {
    pub kind: DerivedKind,
    pub algorithm_version: u32,
    pub source: Digest,
    pub dependencies: &'a BTreeMap<&'a str, Digest>,
    /// Canonical, kind-specific settings, such as frame, texture size, or text color.
    pub parameters: &'a [u8],
}

impl DerivedInput<'_> {
    pub fn write_preimage(&self, mut write: impl FnMut(&[u8])) -> Result<(), FingerprintError> {
        let count =
            u32::try_from(self.dependencies.len()).map_err(|_| FingerprintError::TooLarge)?;
        if self.dependencies.contains_key("") {
            return Err(FingerprintError::InvalidLabel);
        }
        write(DERIVED_FORMAT);
        field(&mut write, self.kind.tag());
        write(&self.algorithm_version.to_be_bytes());
        write(&self.source);
        write(&count.to_be_bytes());
        for (path, digest) in self.dependencies {
            field(&mut write, path.as_bytes());
            write(digest);
        }
        field(&mut write, self.parameters);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelIdentity {
    pub fingerprint: Digest,
    pub structure_sha256: Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incompatibility {
    StructureChanged,
    ArmatureMissing,
}

impl ModelIdentity {
    pub fn check(
        self,
        inspected: Self,
        armature: &str,
        armatures: &BTreeSet<&str>,
    ) -> Result<(), Incompatibility> {
        if self != inspected {
            return Err(Incompatibility::StructureChanged);
        }
        if !armatures.contains(armature) {
            return Err(Incompatibility::ArmatureMissing);
        }
        Ok(())
    }
}

pub struct AssetRevision<'a> {
    pub structure: ModelIdentity,
    pub materials: &'a BTreeMap<&'a str, Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevisionImpact<'a> {
    Unchanged,
    MaterialsChanged(BTreeSet<&'a str>),
    StructureChanged,
}

impl<'a> AssetRevision<'a> {
    pub fn compare(&self, next: &Self) -> RevisionImpact<'a> {
        if self.structure != next.structure {
            return RevisionImpact::StructureChanged;
        }
        let changed: BTreeSet<_> = self
            .materials
            .keys()
            .chain(next.materials.keys())
            .copied()
            .filter(|path| self.materials.get(path) != next.materials.get(path))
            .collect();
        if changed.is_empty() {
            RevisionImpact::Unchanged
        } else {
            RevisionImpact::MaterialsChanged(changed)
        }
    }
}
