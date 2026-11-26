#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use embassy_executor::Spawner;
use embassy_stm32::time::Hertz;
use embassy_stm32::i2c::I2c;
use embassy_time::Timer;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("Start test Senzor Culoare (TCS34725)");
    let p = embassy_stm32::init(Default::default());

    // Initializam I2C pe pinii PB8 (SCL) si PB9 (SDA)
	let mut i2c = I2c::new_blocking(p.I2C1, p.PB6, p.PB7, Default::default());
    // Adresa standard a senzorului TCS3472
    let address = 0x29;

    // --- ACTIVARE SENZOR ---
    // Trimitem comanda catre "Enable Register" (0x00) cu valoarea 0x03 (Power ON + ADC Enable)
    let init_result = i2c.blocking_write(address, &[0x80 | 0x00, 0x03]);
    
    if init_result.is_err() {
        error!("Eroare I2C: Nu gasesc senzorul! Verifica pinii SCL/SDA si alimentarea.");
    } else {
        info!("Senzor pornit cu succes!");
    }

    Timer::after_millis(10).await;

    loop {
        let mut data = [0u8; 8];
        
        // --- CITIRE CULORI ---
        // Cerem date incepand de la registrul "Clear Channel" (0x14).
        // Setam bitul de Command (0x80) si bitul de Auto-Increment (0x20) => 0xA0 | 0x14
        match i2c.blocking_write_read(address, &[0xA0 | 0x14], &mut data) {
            Ok(_) => {
                // Senzorul trimite byte-ul Low, apoi High
                let clear = (data[1] as u16) << 8 | (data[0] as u16);
                let red   = (data[3] as u16) << 8 | (data[2] as u16);
                let green = (data[5] as u16) << 8 | (data[4] as u16);
                let blue  = (data[7] as u16) << 8 | (data[6] as u16);

                // Afisam intensitatile pe culori
                info!("Clear (Lumina): {} | Red: {} | Green: {} | Blue: {}", clear, red, green, blue);
            }
            Err(_) => error!("Senzorul s-a deconectat."),
        }

        // Citim la fiecare jumatate de secunda
        Timer::after_millis(500).await;
    }
}