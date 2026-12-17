pub const MEMORY_MAP_SIZE: usize = 4096 * 4;
pub const UEFI_PAGE_SIZE: usize = 4096;

#[allow(unused)]
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryType {
    ReservedMemory,
    LoaderCode,
    LoaderData,
    BootServicesCode,
    BootServicesData,
    RuntimeServicesCode,
    RuntimeServicesData,
    ConventionalMemory,
    UnusableMemory,
    ACPIReclaimMemory,
    ACPIMemoryNVS,
    MemoryMappedIO,
    MemoryMappedIOPortSpace,
    PalCode,
    PersistentMemory,
    MaxMemory,
}

/// [7.2.3. EFI_BOOT_SERVICES.GetMemoryMap()](https://uefi.org/specs/UEFI/2.11/07_Services_Boot_Services.html#efi-boot-services-getmemorymap)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct EFIMemoryDescriptor {
    pub typ: MemoryType,
    pub physical_start: u64,
    pub virtual_start: u64,
    pub number_of_pages: u64,
    pub attribute: u64,
}

impl EFIMemoryDescriptor {
    pub fn is_available(&self) -> bool {
        self.typ.eq(&MemoryType::BootServicesCode)
            || self.typ.eq(&MemoryType::BootServicesData)
            || self.typ.eq(&MemoryType::ConventionalMemory)
    }
}

#[derive(Debug)]
pub struct MemoryMap {
    pub size: usize,
    pub buf: [u8; MEMORY_MAP_SIZE],
    pub map_key: usize,
    pub descriptor_size: usize,
    pub version: u32,
}

impl Default for MemoryMap {
    fn default() -> Self {
        Self {
            size: MEMORY_MAP_SIZE,
            buf: [0; MEMORY_MAP_SIZE],
            map_key: 0,
            descriptor_size: 0,
            version: 0,
        }
    }
}

impl MemoryMap {
    pub fn iter(&self) -> MemoryDescriptorVisitor<'_> {
        MemoryDescriptorVisitor::new(self)
    }
}

#[derive(Debug)]
pub struct MemoryDescriptorVisitor<'a> {
    memory_map: &'a MemoryMap,
    offset: usize,
}

impl<'a> MemoryDescriptorVisitor<'a> {
    pub fn new(memory_map: &'a MemoryMap) -> Self {
        Self {
            memory_map,
            offset: 0,
        }
    }
}

impl Iterator for MemoryDescriptorVisitor<'_> {
    type Item = EFIMemoryDescriptor;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset > self.memory_map.size - self.memory_map.descriptor_size {
            return None;
        }

        let descriptor = self
            .memory_map
            .buf
            .get(self.offset)
            .map(|p| unsafe { *(p as *const u8 as *const EFIMemoryDescriptor) });

        self.offset += self.memory_map.descriptor_size;
        descriptor
    }
}
