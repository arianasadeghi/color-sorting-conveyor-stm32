#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_time::Timer;
use cortex_m::asm::delay;

// Functie simpla pentru delay de microsecunde
fn delay_us(us: u32) {
    delay(64 * us); 
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("--- START TEST IZOLAT CANTAR (HX711) ---");
    let p = embassy_stm32::init(Default::default());

    // Pinii tai pentru HX711
    let dat = Input::new(p.PB10, Pull::None);
    let mut clk = Output::new(p.PC0, Level::Low, Speed::High);

    info!("Asteptam ca senzorul sa traga pinul DAT in LOW...");

    loop {
        // 1. Verificam daca senzorul este gata sa trimita date
        if dat.is_low() {
            let mut valoare: i32 = 0;
            
            // 2. Citim cei 24 de biti de date
            for _ in 0..24 {
                clk.set_high();
                delay_us(1);
                
                valoare = (valoare << 1) | (if dat.is_high() { 1 } else { 0 });
                
                clk.set_low();
                delay_us(1);
            }
            
            // 3. Pulsul 25 - Obligatoriu pentru a incheia comunicarea 
            // si a seta senzorul pentru urmatoarea citire
            clk.set_high(); 
            delay_us(1); 
            clk.set_low(); 
            delay_us(1);
            
            // 4. Conversia matematică din complement față de 2 (pe 24 biți)
            let greutate = if valoare & 0x800000 != 0 { 
                valoare - 0x1000000 
            } else { 
                valoare 
            };
            
            info!("✅ Greutate bruta: {}", greutate);
            
        } else {
            // Daca programul ajunge aici, inseamna ca HX711 refuza sa comunice
            // si tine linia blocata pe 3.3V (de aici provenea acel -1 constant).
            warn!("⚠️ Senzorul este BLOCAT (DAT este HIGH). Verifica lipiturile si firele.");
        }

        // Citim doar o data la 500ms ca sa ai timp sa urmaresti clar terminalul
        Timer::after_millis(500).await;
    }
}