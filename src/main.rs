#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use panic_probe as _;

use cortex_m::asm::delay;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Level, Output, OutputType, Pull, Speed};
use embassy_stm32::i2c::I2c;
use embassy_stm32::mode::Blocking;
use embassy_stm32::peripherals::TIM2;
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::{Hertz, hz};
use embassy_stm32::timer::{
    Ch1,
    low_level::OutputPolarity,
    simple_pwm::{PwmPin, SimplePwm},
};
use embassy_time::Timer;

// --- FUNCTII AJUTATOARE ---

fn delay_us(us: u32) {
    delay(64 * us);
}

fn send_cmd(spi: &mut Spi<Blocking>, cs: &mut Output, dc: &mut Output, cmd: u8) {
    dc.set_low();
    cs.set_low();
    let _ = embedded_hal::spi::SpiBus::write(spi, &[cmd]);
    cs.set_high();
}

fn send_data(spi: &mut Spi<Blocking>, cs: &mut Output, dc: &mut Output, data: &[u8]) {
    dc.set_high();
    cs.set_low();
    let _ = embedded_hal::spi::SpiBus::write(spi, data);
    cs.set_high();
}

fn fill_screen(spi: &mut Spi<Blocking>, cs: &mut Output, dc: &mut Output, color: [u8; 2]) {
    send_cmd(spi, cs, dc, 0x2A);
    send_data(spi, cs, dc, &[0x00, 0x00, 0x00, 127]);

    send_cmd(spi, cs, dc, 0x2B);
    send_data(spi, cs, dc, &[0x00, 0x00, 0x00, 159]);

    send_cmd(spi, cs, dc, 0x2C);

    dc.set_high();
    cs.set_low();

    for _ in 0..20480 {
        let _ = embedded_hal::spi::SpiBus::write(spi, &color);
    }
    cs.set_high();
}

fn servo_duty_cycle_fraction_for_angle(angle: u8) -> u16 {
    const MIN_PULSE_US: u32 = 500;
    const MAX_PULSE_US: u32 = 2500;
    const PERIOD_US: u32 = 20000;

    let pulse = angle as u32 * (MAX_PULSE_US - MIN_PULSE_US) / 180 + MIN_PULSE_US;
    let period_fraction = ((pulse * 10000) / PERIOD_US) as u16;

    period_fraction
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("Start sistem MEGA unificat: Sortare Interactiva");
    let p = embassy_stm32::init(Default::default());

    // --- INITIALIZARE BUTON INTERACTIV (PC13 - Butonul Albastru de pe Nucleo) ---
    let mut buton = Input::new(p.PC13, Pull::None);

    // --- INITIALIZARE ECRAN ---
    let mut cs = Output::new(p.PC9, Level::High, Speed::VeryHigh);
    let mut dc = Output::new(p.PA8, Level::Low, Speed::VeryHigh);
    let mut rst = Output::new(p.PC7, Level::High, Speed::VeryHigh);

    rst.set_low();
    Timer::after_millis(150).await;
    rst.set_high();
    Timer::after_millis(150).await;

    let mut spi_config = SpiConfig::default();
    spi_config.frequency = Hertz(4_000_000);
    let mut spi = Spi::new_blocking_txonly(p.SPI1, p.PA5, p.PA7, spi_config);

    send_cmd(&mut spi, &mut cs, &mut dc, 0x01);
    Timer::after_millis(150).await;
    send_cmd(&mut spi, &mut cs, &mut dc, 0x11);
    Timer::after_millis(150).await;
    send_cmd(&mut spi, &mut cs, &mut dc, 0x3A);
    send_data(&mut spi, &mut cs, &mut dc, &[0x05]);
    send_cmd(&mut spi, &mut cs, &mut dc, 0x29);
    Timer::after_millis(100).await;

    info!("Coloram ecranul...");
    fill_screen(&mut spi, &mut cs, &mut dc, [0x00, 0x00]);

    // --- INITIALIZARE SERVO (PA0) ---
    let servo_pwm_pin: PwmPin<'_, TIM2, Ch1> = PwmPin::new(p.PA0, OutputType::PushPull);
    let mut pwm = SimplePwm::new(
        p.TIM2,
        Some(servo_pwm_pin),
        None,
        None,
        None,
        hz(50),
        Default::default(),
    );
    let mut servo = pwm.ch1();
    servo.enable();
    servo.set_polarity(OutputPolarity::ActiveHigh);
    servo.set_duty_cycle_fraction(servo_duty_cycle_fraction_for_angle(0), 10000);

    // --- INITIALIZARE SENZOR CULOARE (I2C) ---
    let mut i2c = I2c::new_blocking(p.I2C1, p.PB6, p.PB7, Default::default());
    let tcs_address = 0x29;
    if i2c
        .blocking_write(tcs_address, &[0x80 | 0x00, 0x03])
        .is_err()
    {
        error!("Eroare I2C: Nu gasesc senzorul de culoare!");
    }
    Timer::after_millis(10).await;

    // --- INITIALIZARE MOTOR PAS CU PAS ---
    let mut in1 = Output::new(p.PC8, Level::Low, Speed::Low);
    let mut in2 = Output::new(p.PB3, Level::Low, Speed::Low);
    let mut in3 = Output::new(p.PB5, Level::Low, Speed::Low);
    let mut in4 = Output::new(p.PB4, Level::Low, Speed::Low);

    let steps = [
        (true, false, false, false),
        (false, true, false, false),
        (false, false, true, false),
        (false, false, false, true),
    ];
    let mut step_index = 0;

    // --- CALIBRARE DINAMICA ---
    info!("Se calibreaza fundalul... Asteapta 1 secunda!");
    let mut sum_clear: u32 = 0;
    let samples = 20;

    for _ in 0..samples {
        let mut data = [0u8; 8];
        if i2c
            .blocking_write_read(tcs_address, &[0xA0 | 0x14], &mut data)
            .is_ok()
        {
            let clear = ((data[1] as u32) << 8) | (data[0] as u32);
            sum_clear += clear;
        }
        Timer::after_millis(50).await;
    }

    let mut banda_clear = (sum_clear / samples) as u16;
    info!("Calibrare finalizata! Referinta setata la: {}", banda_clear);

    // --- VARIABILE PENTRU MODURILE DE SORTARE ---
    let moduri_sortare = ["ROSU", "VERDE", "ALBASTRU", "GALBEN", "ALB", "ROZ"];
    let culori_moduri = [
        [0xF8, 0x00], // ROSU
        [0x07, 0xE0], // VERDE
        [0x00, 0x1F], // ALBASTRU
        [0xFF, 0xE0], // GALBEN
        [0xFF, 0xFF], // ALB
        [0xF8, 0x11], // ROZ
    ];
    // Incepe prin a respinge ROSU
    let mut mod_curent = 0;

    let mut buton_apasat_anterior = false;

    info!(
        "Pornim banda! MOD CURENT: Vom respinge obiectele de culoare {}",
        moduri_sortare[mod_curent]
    );

    let mut color_counter = 0;
    let prag_detectie: u16 = 80;

    loop {
        // --- VERIFICAM BUTONUL (Cu Edge Detection si Feedback Vizual) ---
        let buton_apasat_acum = buton.is_low();

        if buton_apasat_acum && !buton_apasat_anterior {
            mod_curent = (mod_curent + 1) % moduri_sortare.len();
            info!(
                "MOD SCHIMBAT! Banda respinge culoarea: {}",
                moduri_sortare[mod_curent]
            );

            // FEEDBACK VIZUAL PE ECRAN:
            // Umplem ecranul cu culoarea noului mod
            fill_screen(&mut spi, &mut cs, &mut dc, culori_moduri[mod_curent]);

            // Il lasam aprins 300 milisecunde ca sa vezi clar ce culoare ai selectat
            Timer::after_millis(300).await;

            // Revenim la ecranul negru (modul de monitorizare)
            fill_screen(&mut spi, &mut cs, &mut dc, [0x00, 0x00]);

            Timer::after_millis(50).await;
        }
        buton_apasat_anterior = buton_apasat_acum;

        // Motor pas cu pas (avansam banda)
        let (s1, s2, s3, s4) = steps[step_index];
        if s1 {
            in1.set_high();
        } else {
            in1.set_low();
        }
        if s2 {
            in2.set_high();
        } else {
            in2.set_low();
        }
        if s3 {
            in3.set_high();
        } else {
            in3.set_low();
        }
        if s4 {
            in4.set_high();
        } else {
            in4.set_low();
        }
        step_index = (step_index + 3) % 4;

        color_counter += 1;

        if color_counter >= 166 {
            color_counter = 0;

            let mut data = [0u8; 8];
            if let Ok(_) = i2c.blocking_write_read(tcs_address, &[0xA0 | 0x14], &mut data) {
                let clear = (data[1] as u16) << 8 | (data[0] as u16);
                let red = (data[3] as u16) << 8 | (data[2] as u16);
                let green = (data[5] as u16) << 8 | (data[4] as u16);
                let blue = (data[7] as u16) << 8 | (data[6] as u16);

                if clear.abs_diff(banda_clear) > prag_detectie {
                    info!(
                        "OBIECT DETECTAT! RAW: Clear:{} | R:{} | G:{} | B:{}",
                        clear, red, green, blue
                    );

                    let mut display_color = [0x00, 0x00];
                    let mut nume_culoare = "NECUNOSCUT";

                    // ==========================================
                    // 1. ALB
                    // ==========================================
                    if red > 100 && green > 120 && blue > 110 && red.abs_diff(green) <= 45 && green.abs_diff(blue) <= 45 && red.abs_diff(blue) <= 45 {
                        display_color = [0xFF, 0xFF]; nume_culoare = "ALB";
                    }
                    else if red > 500 && green > 500 && blue > 500 && red.abs_diff(green) <= 60 && green.abs_diff(blue) <= 60 {
                        display_color = [0xFF, 0xFF]; nume_culoare = "ALB";
                    }
                    // ==========================================
                    // 2. ROZ
                    // ==========================================
                    else if red >= 190
                        && red <= 240
                        && green >= 180
                        && green <= 230
                        && blue >= 180
                        && blue <= 230
                        && red >= green
                        && blue >= green
                    {
                        display_color = [0xF8, 0x11];
                        nume_culoare = "ROZ";
                    } else if red > 300 && blue > 220 && green < 250 {
                        display_color = [0xF8, 0x11];
                        nume_culoare = "ROZ";
                    } else if red.abs_diff(blue) <= 8 && red > (green + 10) && blue > (green + 10) {
                        display_color = [0xF8, 0x11];
                        nume_culoare = "ROZ";
                    } else if red > (green + 40)
                        && red > (blue + 40)
                        && blue > green
                        && blue.abs_diff(green) <= 15
                    {
                        display_color = [0xF8, 0x11];
                        nume_culoare = "ROZ";
                    } else if red > (green + 40) && blue > (green + 15) && red > (blue + 20) {
                        display_color = [0xF8, 0x11];
                        nume_culoare = "ROZ";
                    }
                    // ==========================================
                    // 3. GALBEN
                    // ==========================================
                    else if red > (blue + 15) && green > (blue + 15) && red.abs_diff(green) <= 30
                    {
                        display_color = [0xFF, 0xE0];
                        nume_culoare = "GALBEN";
                    }
                    // ==========================================
                    // 4. VERDE
                    // ==========================================
                    else if green > (red + 15) && green > (blue + 15) {
                        display_color = [0x07, 0xE0];
                        nume_culoare = "VERDE";
                    }
                    // ==========================================
                    // 5. ROSU
                    // ==========================================
                    else if red > (green + 30) && red > (blue + 30) && blue < (green + 15) {
                        display_color = [0xF8, 0x00];
                        nume_culoare = "ROSU";
                    }
                    // ==========================================
                    // 6. ALBASTRU
                    // ==========================================
                    else if blue > red && blue > green && green > (red + 5) {
                        display_color = [0x00, 0x1F];
                        nume_culoare = "ALBASTRU";
                    } else if blue > (red + 20) && blue > (green + 20) {
                        display_color = [0x00, 0x1F];
                        nume_culoare = "ALBASTRU";
                    }

                    info!("Culoare identificata: {}", nume_culoare);

                    // ==========================================
                    // NOU: FEEDBACK VIZUAL PENTRU NECUNOSCUT
                    // ==========================================
                    if nume_culoare == "NECUNOSCUT" {
                        // Banda "pune frana" si ecranul clipeste rapid ca o alarma
                        for _ in 0..3 {
                            fill_screen(&mut spi, &mut cs, &mut dc, [0xFF, 0xFF]); // Alb (sau pune [0x84, 0x10] pt Gri)
                            Timer::after_millis(100).await;
                            fill_screen(&mut spi, &mut cs, &mut dc, [0x00, 0x00]); // Negru
                            Timer::after_millis(100).await;
                        }
                    } else {
                        // Daca a recunoscut culoarea, umplem ecranul normal
                        fill_screen(&mut spi, &mut cs, &mut dc, display_color);
                    }

                    // ==========================================
                    // LOGICA DE SORTARE
                    // ==========================================
                    let culoare_tinta = moduri_sortare[mod_curent];

                    // Respingem piesa daca e culoarea setata SAU daca e ceva dubios/necunoscut
                    if nume_culoare == culoare_tinta || nume_culoare == "NECUNOSCUT" {
                        info!(
                            "PIESA RESPINSA ({}). Activam bratul servo!",
                            nume_culoare
                        );

                        // FAZA 1: ASTEAPTA (Piesa merge in dreptul bratului)
                        for _ in 0..1000 {
                            let (s1, s2, s3, s4) = steps[step_index];
                            if s1 {
                                in1.set_high();
                            } else {
                                in1.set_low();
                            }
                            if s2 {
                                in2.set_high();
                            } else {
                                in2.set_low();
                            }
                            if s3 {
                                in3.set_high();
                            } else {
                                in3.set_low();
                            }
                            if s4 {
                                in4.set_high();
                            } else {
                                in4.set_low();
                            }
                            step_index = (step_index + 3) % 4;
                            Timer::after_millis(3).await;
                        }

                        // FAZA 2: SERVO INAINTE (Loveste)
                        for angle in 0..=180 {
                            servo.set_duty_cycle_fraction(
                                servo_duty_cycle_fraction_for_angle(angle),
                                10000,
                            );
                            for _ in 0..3 {
                                let (s1, s2, s3, s4) = steps[step_index];
                                if s1 {
                                    in1.set_high();
                                } else {
                                    in1.set_low();
                                }
                                if s2 {
                                    in2.set_high();
                                } else {
                                    in2.set_low();
                                }
                                if s3 {
                                    in3.set_high();
                                } else {
                                    in3.set_low();
                                }
                                if s4 {
                                    in4.set_high();
                                } else {
                                    in4.set_low();
                                }
                                step_index = (step_index + 3) % 4;
                                Timer::after_millis(3).await;
                            }
                        }

                        // FAZA 3: MENTINE BRATUL
                        for _ in 0..166 {
                            let (s1, s2, s3, s4) = steps[step_index];
                            if s1 {
                                in1.set_high();
                            } else {
                                in1.set_low();
                            }
                            if s2 {
                                in2.set_high();
                            } else {
                                in2.set_low();
                            }
                            if s3 {
                                in3.set_high();
                            } else {
                                in3.set_low();
                            }
                            if s4 {
                                in4.set_high();
                            } else {
                                in4.set_low();
                            }
                            step_index = (step_index + 3) % 4;
                            Timer::after_millis(3).await;
                        }

                        // FAZA 4: SERVO INAPOI (Se retrage)
                        for angle in (0..=180).rev() {
                            servo.set_duty_cycle_fraction(
                                servo_duty_cycle_fraction_for_angle(angle),
                                10000,
                            );
                            for _ in 0..3 {
                                let (s1, s2, s3, s4) = steps[step_index];
                                if s1 {
                                    in1.set_high();
                                } else {
                                    in1.set_low();
                                }
                                if s2 {
                                    in2.set_high();
                                } else {
                                    in2.set_low();
                                }
                                if s3 {
                                    in3.set_high();
                                } else {
                                    in3.set_low();
                                }
                                if s4 {
                                    in4.set_high();
                                } else {
                                    in4.set_low();
                                }
                                step_index = (step_index + 3) % 4;
                                Timer::after_millis(3).await;
                            }
                        }
                    } else {
                        // PIESA ACCEPTATA (Nu e de respins)
                        info!("PIESA ACCEPTATA ({}). O lasam sa treaca...", nume_culoare);

                        // Rotim banda de ajuns incat sa iasa din senzor FARA sa activam bratul
                        for _ in 0..1200 {
                            // Mai multi pasi ca sa se duca departe piesa
                            let (s1, s2, s3, s4) = steps[step_index];
                            if s1 {
                                in1.set_high();
                            } else {
                                in1.set_low();
                            }
                            if s2 {
                                in2.set_high();
                            } else {
                                in2.set_low();
                            }
                            if s3 {
                                in3.set_high();
                            } else {
                                in3.set_low();
                            }
                            if s4 {
                                in4.set_high();
                            } else {
                                in4.set_low();
                            }
                            step_index = (step_index + 3) % 4;
                            Timer::after_millis(3).await;
                        }
                    }

                    fill_screen(&mut spi, &mut cs, &mut dc, [0x00, 0x00]);
                    info!("Sortare completă. Sistemul revine la monitorizare.");
                } else {
                    banda_clear = ((banda_clear as u32 * 9 + clear as u32) / 10) as u16;
                }
            }
        }

        Timer::after_millis(3).await;
    }
}
