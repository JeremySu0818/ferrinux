//! ACPI `_PRT` routing-table decoding (`drivers/acpi/pci_irq.c`).
//!
//! The AML method returns a package of four-element packages.  Each entry
//! contains Address, Pin, Source and SourceIndex.  The iterator keeps the
//! nested package representation instead of flattening it into integers.

use super::aml::{Elem, ElemIter, PkgView};
use super::{AcpiErr, AcpiResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrtSource<'a> {
    /// A four-character link NameSeg.
    LinkName([u8; 4]),
    /// A string Form of a link path.
    LinkStr(&'a [u8]),
    /// A static GSI (the source is NULL and SourceIndex is the GSI).
    Gsi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrtEntry<'a> {
    pub device: u32,
    pub function: u32,
    /// PCI encoding: AML pin zero becomes INTA (one).
    pub pin: u8,
    pub source: PrtSource<'a>,
    pub source_index: u32,
}

impl PrtEntry<'_> {
    /// `acpi_pci_link_allocate_irq` accepts only resource index zero for
    /// link-backed entries.  A static GSI uses SourceIndex as its IRQ and
    /// is not subject to that link-resource restriction.
    pub fn validate_link_allocation(&self) -> AcpiResult<()> {
        match self.source {
            PrtSource::LinkName(_) | PrtSource::LinkStr(_) if self.source_index != 0 => {
                Err(AcpiErr::AmlBadParameter)
            }
            _ => Ok(()),
        }
    }
}

pub struct PrtEntries<'a> {
    entries: ElemIter<'a>,
    rev: u8,
}

impl<'a> PrtEntries<'a> {
    pub fn new(raw: &'a [u8], rev: u8) -> AcpiResult<Self> {
        Ok(PrtEntries {
            entries: PkgView::parse(raw)?.elements(rev),
            rev,
        })
    }

    /// Find the first entry for a PCI device and one-based interrupt pin.
    pub fn find(mut self, device: u32, pin: u8) -> AcpiResult<Option<PrtEntry<'a>>> {
        for entry in self.by_ref() {
            let entry = entry?;
            if entry.device == device && entry.pin == pin {
                return Ok(Some(entry));
            }
        }
        Ok(None)
    }

    fn parse_entry(&self, outer: AcpiResult<Elem<'a>>) -> AcpiResult<PrtEntry<'a>> {
        let nested = match outer? {
            Elem::Nested(raw) => raw,
            _ => return Err(AcpiErr::AmlOperandType),
        };
        let mut fields = PkgView::parse(nested)?.elements(self.rev);
        let address = next_int(&mut fields)?;
        let pin = next_int(&mut fields)?;
        let source = match fields.next().ok_or(AcpiErr::AmlTruncated)? {
            Ok(Elem::NameSeg(name)) => PrtSource::LinkName(name),
            Ok(Elem::Str(path)) if !path.is_empty() => PrtSource::LinkStr(path),
            Ok(Elem::Int(0)) => PrtSource::Gsi,
            Ok(_) => return Err(AcpiErr::AmlOperandType),
            Err(error) => return Err(error),
        };
        let source_index = next_int(&mut fields)?;
        if fields.next().is_some() {
            return Err(AcpiErr::AmlPackageLimit);
        }
        let device = ((address >> 16) & 0xffff) as u32;
        let function = (address & 0xffff) as u32;
        let pin = pin
            .checked_add(1)
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(AcpiErr::AmlPackageLimit)?;
        let source_index = u32::try_from(source_index).map_err(|_| AcpiErr::AmlPackageLimit)?;
        Ok(PrtEntry {
            device,
            function,
            pin,
            source,
            source_index,
        })
    }
}

impl<'a> Iterator for PrtEntries<'a> {
    type Item = AcpiResult<PrtEntry<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        let outer = self.entries.next()?;
        Some(self.parse_entry(outer))
    }
}

fn next_int(fields: &mut ElemIter<'_>) -> AcpiResult<u64> {
    match fields.next().ok_or(AcpiErr::AmlTruncated)? {
        Ok(Elem::Int(value)) => Ok(value),
        Ok(_) => Err(AcpiErr::AmlOperandType),
        Err(error) => Err(error),
    }
}
