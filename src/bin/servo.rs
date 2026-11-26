#![no_std]
#![no_main]

use defmt::{debug, info};
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::{
    gpio::OutputType,
    peripherals::TIM2,
    time::hz,
    timer::{
        Ch1, // Modificat aici: PA0 foloseste Canalul 1 (Ch1)
        low_level::OutputPolarity,
        simple_pwm::{PwmPin, SimplePwm},
    },
};
use embassy_time::Timer;
use panic_probe as _;

// Am redenumit-o ca sa reflecte ca acum folosim o fractie de 10.000, nu 1000
fn servo_duty_cycle_fraction_for_angle(angle: u8) -> u16 {
    const MIN_PULSE_US: u32 = 500; 
    const MAX_PULSE_US: u32 = 2500; 
    const PERIOD_US: u32 = 20000; 

    let pulse = angle as u32 * (MAX_PULSE_US - MIN_PULSE_US) / 180 + MIN_PULSE_US;

    // AICI E SECRETUL: Inmultim cu 10.000 in loc de 1.000 pentru o precizie de 10x mai mare
    let period_fraction = ((pulse * 10000) / PERIOD_US) as u16;

    period_fraction
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let peripherals = embassy_stm32::init(Default::default());
    info!("Device started - Test Servo pe PA0");

    // PA0 can be connected for PWM to Channel 1 of TIM 2
    // The `PwmPin` sets the correct configuration of the MODER and
    // the Alternate Function of the pin PA0.
    let servo_pwm_pin: PwmPin<'_, TIM2, Ch1> = PwmPin::new(peripherals.PA0, OutputType::PushPull);

    // Enable PWM for TIM2
    // only Channel 1 will be used and connected to pin PA0
    let mut pwm = SimplePwm::new(
        peripherals.TIM2,    // Timer 2 peripheral
        Some(servo_pwm_pin), // Channel 1 output (PA0)
        None,                // Channel 2 not used
        None,                // Channel 3 not used
        None,                // Channel 4 not used
        hz(50),              // the servo needs a PWM frequency of 50 Hz
        Default::default(),  // Default configuration
    );

    // Get a mutable reference to channel 1 of TIM 2 to control it
    let mut servo = pwm.ch1();

    // Start PWM on the channel
    servo.enable();

    // The PWM polarity configures what the duty cycle means:
    // - ActiveHigh (default) -> the amount of time the PWM signal is HIGH
    // - ActiveLow -> the amount of time the PWM signal is LOW
    //
    // The servo reads the amount of time the signal is HIGH.
    servo.set_polarity(OutputPolarity::ActiveHigh);

    loop {
        info!("Bratul se misca LIN spre 180 de grade...");
        
        for angle in 0..=180 {
            let fraction = servo_duty_cycle_fraction_for_angle(angle);
            
            // Atentie: Acum folosim 10000 ca denominator!
            servo.set_duty_cycle_fraction(fraction, 10000);
            
            // 20ms = o perioada perfecta la frecventa de 50Hz
            Timer::after_millis(20).await;
        }

        Timer::after_millis(500).await;

        info!("Bratul revine LIN la 0 grade...");
        
        for angle in (0..=180).rev() {
            let fraction = servo_duty_cycle_fraction_for_angle(angle);
            servo.set_duty_cycle_fraction(fraction, 10000);
            
            Timer::after_millis(20).await;
        }

        Timer::after_millis(1000).await;
    }
}