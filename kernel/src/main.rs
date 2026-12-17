// #![feature(str_from_raw_parts)]
#![feature(abi_x86_interrupt)]
#![allow(future_incompatible)]
#![no_std]
#![no_main]

use core::{cell::RefCell, fmt::Write};

#[macro_use]
mod macros;

#[rustfmt::skip]
r#mod!(fonts, console, frame_buffer, graphics, mouse, pci, x86, usb, interrupt, queue);

use share::memory_map::{MemoryMap, MemoryType};

use crate::console::console;
use crate::frame_buffer::{BGRPixelWriter, FrameBufferConfig, PixelFormat, Rgb, pixel_writer};
use crate::graphics::{Vector2D, draw_rectangle};
use crate::interrupt::{
    DescriptorType, IDT, InterruptDescriptor, InterruptFrame, InterruptVector, make_idt_attr,
    notify_end_of_interrupt, set_idt_entry,
};
use crate::mouse::mouse_cursor;
use crate::pci::{DEVICES, read_bar, scan_all_bus};
use crate::queue::ArrayQueue;
use crate::usb::xhc;

pub type Result<T> = core::result::Result<T, &'static str>;

pub struct Global<T> {
    inner: RefCell<Option<T>>,
}

unsafe impl<T> Sync for Global<T> {}

impl<T> Global<T> {
    const fn new() -> Self {
        Self {
            inner: RefCell::new(None),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum MessageType {
    InterruptXHCI,
}

#[derive(Debug, Clone, Copy)]
struct Message {
    typ: MessageType,
}

static mut MAIN_QUEUE: ArrayQueue<Message, 32> = ArrayQueue::new();

#[repr(align(16))]
struct KernelMainStack([u8; 1024 * 1024]);

static mut KERNEL_MAIN_STACK: KernelMainStack = KernelMainStack([0; 1024 * 1024]);

#[unsafe(no_mangle)]
extern "C" fn kernel_main(
    frame_buffer_config: &'static mut FrameBufferConfig,
    memory_map: &'static MemoryMap,
) -> ! {
    main(frame_buffer_config, memory_map).unwrap();
    loop {
        x86::halt();
    }
}

fn main(
    frame_buffer_config: &'static mut FrameBufferConfig,
    memory_map: &'static MemoryMap,
) -> Result<()> {
    frame_buffer_config.frame_buffer().fill(0);
    let writer = match frame_buffer_config.pixel_format {
        PixelFormat::BGRR => BGRPixelWriter::new(frame_buffer_config),
        _ => unimplemented!(),
    };
    frame_buffer::init(writer);
    console::init(Rgb::white(), Rgb::black());
    mouse::init(Rgb::black(), 200, 100)?;
    pci::init();

    draw_rectangle(
        &Vector2D::new(100, 100),
        &Vector2D::new(100, 100),
        Rgb::red(),
    )?;

    scan_all_bus()?;

    let Some(ref devices) = *DEVICES.inner.borrow() else {
        panic!("failed to get devices");
    };

    let xhc_dev = devices
        .iter()
        .filter_map(|dev| {
            let dev = (*dev)?;
            // println!("0x{:04x}", read_vendor_id_from_device(&dev));
            if dev.class_code.eq(&(0x0c, 0x03, 0x30))
            //&& read_vendor_id_from_device(&dev).eq(&0x8086)
            {
                return Some(dev);
            }
            None
        })
        .next()
        .ok_or("no xhci device")?;

    dbg!(&xhc_dev);

    let cs = x86::get_cs();
    let attr = make_idt_attr(DescriptorType::InterruptGate(), 0, true, 0);
    set_idt_entry(
        unsafe { &mut IDT[InterruptVector::Xhci().get()] },
        attr,
        interrupt_handler_xhci as *const fn() as _,
        cs,
    );

    #[allow(static_mut_refs)]
    let param = x86::IdtParam {
        limit: size_of::<[InterruptDescriptor; 256]>() as u16 - 1,
        base: unsafe { &IDT[0] as *const InterruptDescriptor as usize },
    };
    x86::load_idt(&param);

    let bsp_local_apic_id = (unsafe { *(0xfee00020 as *const u32) } >> 24) as u8;
    dbg!(bsp_local_apic_id);

    pci::configure_msi_fixed_destination(
        &xhc_dev,
        bsp_local_apic_id,
        pci::MSITriggerMode::Level,
        pci::MSIDeliveryMode::Fixed(),
        InterruptVector::Xhci().get() as u8,
        0,
    )?;

    let xhc_bar = read_bar(&xhc_dev, 0)?;
    let xhc_mmio_base = xhc_bar & !0xf;

    println!(
        "xhc_bar: 0x{:08x}, xhc_mmio_base: 0x{:08x}",
        xhc_bar, xhc_mmio_base
    );

    memory_map
        .iter()
        .filter(|d| d.is_available())
        .for_each(|d| {
            println!(
                "type: {:?}, num pages: {}, pysical start: 0x{:x},",
                d.typ, d.number_of_pages, d.physical_start
            );
        });

    usb::init(xhc_mmio_base as usize);
    let xhc = xhc();
    xhc.initialize()?;
    xhc.run()?;

    // x86::sti();

    usb::register_mouse_observer(mouse_observer);
    xhc.configure_port();

    loop {
        x86::cli();
        let queue = unsafe { &mut *{ &raw mut MAIN_QUEUE } };

        if queue.count() == 0 {
            x86::sti();
            x86::halt();
            continue;
        }

        let msg = queue.pop().unwrap();
        x86::sti();

        match msg.typ {
            MessageType::InterruptXHCI => {
                while xhc.process_event_ring_has_front() {
                    xhc.process_event();
                }
            }
            _ => {}
        };
    }

    Ok(())
}

extern "C" fn mouse_observer(dx: i8, dy: i8) {
    _ = mouse_cursor().move_relative(Vector2D::new(dx as i32, dy as i32));
}

extern "x86-interrupt" fn interrupt_handler_xhci(_: InterruptFrame) {
    let queue = unsafe { &mut *{ &raw mut MAIN_QUEUE } };
    queue.push(Message {
        typ: MessageType::InterruptXHCI,
    });
    notify_end_of_interrupt();
}

#[panic_handler]
fn panic_impl(info: &core::panic::PanicInfo) -> ! {
    println!();
    println!("PANIC!!!");
    println!("{info}");

    loop {
        x86::halt();
    }
}
