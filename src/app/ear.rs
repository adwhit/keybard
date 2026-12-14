//! Terminal ear practice. Keep the score and upcoming notes off screen.
use crate::ear::Ear;
use crate::midi_port::{PortChoice, select_port};
use crate::music::MidiNote;
use crate::synth::{Instrument, SAMPLE_RATE};
use rodio::cpal::{self, traits::HostTrait};
use rodio::{ChannelCount, Player, SampleRate, buffer::SamplesBuffer};
use std::io::{self, Write};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum EarError {
    #[error("Cannot open audio output")]
    Audio,
    #[error("Cannot open the requested MIDI input")]
    Midi,
    #[error("Use --midi-port with echo. Intervals takes a number from 1 to 12.")]
    Input,
    #[error(transparent)]
    Console(#[from] io::Error),
    #[error(transparent)]
    Song(#[from] crate::Error),
}

fn keyboard(
    name: &str,
) -> Result<
    (
        midir::MidiInputConnection<()>,
        crossbeam_channel::Receiver<MidiNote>,
    ),
    EarError,
> {
    let input = midir::MidiInput::new("keybard-echo").map_err(|_| EarError::Midi)?;
    let ports = input.ports();
    let names: Vec<_> = ports
        .iter()
        .map(|p| input.port_name(p).unwrap_or_default())
        .collect();
    let i = select_port(&names, &PortChoice::Named(name.into())).ok_or(EarError::Midi)?;
    let (tx, rx) = crossbeam_channel::bounded(32);
    let connection = input
        .connect(
            &ports[i],
            "keybard-echo",
            move |_, bytes, _| {
                if let [status, key, velocity, ..] = bytes
                    && status & 0xf0 == 0x90
                    && *velocity > 0
                    && let Ok(note) = MidiNote::new(*key)
                {
                    let _ = tx.try_send(note);
                }
            },
            (),
        )
        .map_err(|_| EarError::Midi)?;
    Ok((connection, rx))
}

pub fn run(
    kind: Ear,
    seed: u32,
    instrument: &Instrument,
    port: Option<&str>,
) -> Result<(), EarError> {
    if port.is_some() && kind == Ear::Intervals {
        return Err(EarError::Input);
    }
    let input = port.map(keyboard).transpose()?;
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(EarError::Audio)?;
    let output = super::audio::open_output(device).map_err(|_| EarError::Audio)?;
    let player = Player::connect_new(output.mixer());
    let mut correct = 0;
    let mut answered = 0;
    match kind {
        Ear::Intervals => println!("How many semitones up? Enter 1 to 12."),
        Ear::Echo => println!(
            "Echo four notes in C major starting on middle C. Type notes like C4 D4 F4 E4."
        ),
    }
    println!("Enter r to replay, s to reveal or q to quit.");
    'round: for question in kind.questions(seed) {
        let samples = crate::render::render_with(&question.song()?, instrument);
        let mut replay = true;
        let right = loop {
            if replay {
                println!("Question {} of 12", answered + 1);
                player.append(SamplesBuffer::new(
                    ChannelCount::MIN,
                    SampleRate::new(SAMPLE_RATE).expect("positive rate"),
                    samples.clone(),
                ));
                player.sleep_until_end();
                replay = false;
                if let Some((_, rx)) = &input {
                    rx.try_iter().for_each(drop);
                    println!(
                        "Play four notes now. After five seconds of silence you can type instead."
                    );
                    let mut played = Vec::new();
                    while played.len() < 4 {
                        let Ok(note) = rx.recv_timeout(Duration::from_secs(5)) else {
                            break;
                        };
                        played.push(note);
                    }
                    if played.len() == 4 {
                        println!(
                            "Played {}",
                            played
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(" ")
                        );
                        break played == question.pitches();
                    }
                }
            }
            print!("Answer > ");
            io::stdout().flush()?;
            let mut line = String::new();
            if io::stdin().read_line(&mut line)? == 0 {
                break 'round;
            }
            match line.trim() {
                "q" => break 'round,
                "r" => replay = true,
                "s" => break false,
                answer => {
                    if let Some(right) = question.grade(answer) {
                        break right;
                    } else {
                        println!("Check the answer format and try again.")
                    }
                }
            }
        };
        correct += u8::from(right);
        answered += 1;
        println!(
            "{} · {}",
            if right { "Correct" } else { "Answer" },
            question.solution()
        );
    }
    println!("{correct} of {answered} correct");
    Ok(())
}
