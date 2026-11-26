#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Output, Level, Speed, Pull};
use embassy_time::Timer;
use cortex_m::asm::delay; // Esențial pentru timing hardware precis

// Această funcție NU este async. Rulează direct pe procesor.
// Așteaptă 1 microsecundă aproximativ (ajustează delay-ul dacă ai nevoie de mai mult)
#[inline(always)]
fn delay_us(us: u32) {
    // STM32U5 rulează la frecvențe mari. delay(80) este aproximativ 1us la 80MHz.
    // Dacă ai placa setată la 160MHz, pune 160.
    for _ in 0..us {
        delay(160); 
    }
}

pub fn read_hx711_blocking(data: &Input, clock: &mut Output) -> i32 {
    // 1. Așteptăm ca pinul DOUT (data) să devină LOW (semnal că senzorul e gata)
    // Punem un timeout de siguranță (1 milion de iterații = ~100ms)
    clock.set_low();
	
	let mut timeout = 0;
    while data.is_high() {
        timeout += 1;
        if timeout > 500_000 { 
			clock.set_high();
            delay_us(1);
            clock.set_low();
            return 0; // Mai încercăm o dată la următorul loop
		} // Eroare: senzorul nu răspunde
    }

    let mut value: u32 = 0;

    // 2. Citim cei 24 de biți
    for i in 0..24 {
        clock.set_high();
        delay_us(1); 
        clock.set_low();
        
        value <<= 1;
        // Capturăm starea pinului într-o variabilă ca să o putem printa
        let bit_is_high = data.is_high(); 
        
        if bit_is_high {
            value |= 1;
        }
        
        // Acum 'i' este valid în acest scope
        defmt::info!("Bit {}: {}", i, bit_is_high);
        
        delay_us(1);
    }

    // 3. Puls extra pentru Gain 128 (obligatoriu)
    clock.set_high();
    delay_us(1);
    clock.set_low();
    delay_us(1);

    // 4. Conversie 24-bit Two's Complement
    if (value & 0x800000) != 0 {
        (value | 0xFF000000) as i32
    } else {
        value as i32
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());

    // CONFIGURARE PINI:
    // Folosim Pull::None pentru a evita interferența cu semnalul senzorului
    let mut hx_data = Input::new(p.PB10, Pull::None);
    let mut hx_clock = Output::new(p.PC0, Level::Low, Speed::High);

    info!("=== TEST HX711 SINCRON (FARA ASYNC) ===");

    loop {
        // Citire sincronă
        let val = read_hx711_blocking(&hx_data, &mut hx_clock);
        
        if val == 0 {
            warn!("Senzor nu raspunde (timeout)");
        } else if val == 0xFFFFFF || val == -1 {
            error!("Eroare comunicare: 0xFFFFFF (Verifica cablurile DT/SCK!)");
        } else {
            info!("Valoare bruta: {}", val);
        }

        // Așteptăm puțin înainte de următoarea citire (aici e singurul loc unde folosim async)
        Timer::after_millis(500).await;
    }
}