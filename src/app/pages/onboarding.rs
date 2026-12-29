use std::{fs::OpenOptions, io::{Read, Write}, os::unix::fs::PermissionsExt, path::PathBuf, sync::{Arc, atomic::{AtomicU64, Ordering}}};

use bytes::Bytes;
use data_encoding::HEXLOWER;
use iced::{Alignment, Length, Task, Theme, border::rounded, futures::StreamExt, widget::{button::Status, column, button, container, progress_bar, row, space, text}};
use s_zip::{ExtractLimits, StreamingZipReader};
use sha2::{Digest, Sha512};
use tokio::sync::Mutex;

use crate::app::{Message, Model, pages::{Page, onboarding::Step::Error}};

// const YTDLP_RELEASE: &'static str = "2026.12.12";
// TODO: Find a way to use format! at comptime
const BASE_URL: &'static str = "https://www.github.com/yt-dlp/yt-dlp/releases/download/2026.12.12";

const CHKSUM_NAME: &'static str = "SHA2-512SUMS";

// Github doesn't return the exact size of the media you gonna download,
// so to show a progress bar we gonna hardcode it :)

// Windows builds are only about 22MiB
#[cfg(target_os = "windows")]
const YTDLP_RELEASE_ESTIMATED_SIZE: u64 = 23068672;

// Non windows builds are about 40 MiB
#[cfg(not(target_os = "windows"))]
const YTDLP_RELEASE_ESTIMATED_SIZE: u64 = 41943040;

#[cfg(not(target_os = "windows"))]
const YTDLP_BINARY_NAME: &'static str = "ytdlp";
#[cfg(target_os = "windows")]
const YTDLP_BINARY_NAME: &'static str = "ytdlp.exe";

// We have to allow this because only 1 architecture will
// be available at for one compilation target.
#[allow(dead_code)]
enum Arch {
    X64,
    X86,
    /// Aarch 64 and arm64 is the same thing!
    Arm64,
    /// Yt-dlp doesn't specify that what arch of macos it supports
    /// so my best guess is that i don't give a fuck.
    Macos,
    
    // Maybe TODO: Armv7i could be here as yt-dlp for linux has a build for it, tho
    // detecting it would be too much work (rust only provides arm or arm64 
    // cfg target_arch despite the fact that 4832574 arm versions exist)
    // and realistically 3 (THREE) people use armv7i, and none of them are using 
    // this schizo ass program. Who am I talking to again?
}
impl Arch {
    pub fn try_get_arch() -> Option<Self> {
        #[cfg(target_os = "macos")]
        return Some(Self::Macos);
        
        #[cfg(target_arch = "x86_64")]
        return Some(Self::X64);

        #[cfg(target_arch = "x86")]
        return Some(Self::X86);

        #[cfg(target_arch = "aarch64")]
        return Some(Self::Arm64);

        // This is reachable if the rest doesn't already 
        // trigger
        #[allow(unreachable_code)]
        None
    }
    
    pub fn get_release_name(&self, os: &str) -> Result<&'static str, String> {
        Ok(match (self, os) {
            (Self::X64, "linux") => "linux",
            (Self::Arm64, "linux") => "linux_aarch64",
            (_, "linux") => return Err("Linux with your architecture (x86 aka 32 bit) is not supported!".into()),

            (Self::Macos, "macos") => "macos",

            (Self::X64, "win") => "win",
            (Self::X86, "win") => "win_x86",
            (Self::Arm64, "win") => "win_arm64",
            _ => return Err("Windows with your architecture is not supported!".into())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Welcome,
    DownloadConfirmation,
    Download,
    Test,
    Error(String)
}
impl Step {
    pub fn next(&self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::DownloadConfirmation),
            Self::DownloadConfirmation => Some(Self::Download),
            Self::Download => Some(Self::Test),
            Self::Test => None,
            Error(_) => None
        }
    }
}

#[derive(Debug)]
enum DownloadProgress{
    Download(Arc<AtomicU64>),
    Checksum,
    Unpacking,
}
impl DownloadProgress {
    pub fn to_percentage(&self) -> f32 {
        match self {
            Self::Download(bytes) => 
                (bytes.load(Ordering::SeqCst) as f32 / YTDLP_RELEASE_ESTIMATED_SIZE as f32) * 0.8,
            Self::Checksum => 0.85,
            // The zipped and the release binary is usually about the same size
            // you cannot really compress a binary, it's just zipped for 
            // security or something
            Self::Unpacking => 0.95
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            Self::Download(_) => "Downloading..",
            Self::Checksum => "Avoiding taxes...",
            Self::Unpacking => "Just one more hill..."
        }.to_owned()
    }
}

#[derive(Debug, Clone)]
pub enum OnboardingMsg {
    Next,
    Quit,
    StartDownload,
    SetToError(String),
}

pub struct Onboarding {
    step: Step,
    download_progress: Arc<Mutex<DownloadProgress>>,
    datadir: PathBuf
}
impl Onboarding {
    pub fn new(datadir: PathBuf) -> Self {
        Self {
            step: Step::Welcome,
            download_progress: Arc::new(Mutex::new(DownloadProgress::Download(Arc::new(AtomicU64::new(0))))),
            datadir
        }
    }
}

pub fn button_style(theme: &Theme, status: Status) -> iced::widget::button::Style {
    iced::widget::button::Style {
        border: rounded(4),
        background: Some(match status {
            Status::Active => theme.extended_palette().primary.base.color,
            Status::Hovered | Status::Pressed => theme.extended_palette().primary.strong.color,
            Status::Disabled => theme.extended_palette().primary.weak.color
        }.into()),
        ..Default::default()
    }
}

impl Page for Onboarding {
    fn view(&self, _model: &Model) -> iced::Element<'_, crate::app::Message> {        
        let ui = container(match &self.step {
            Step::Welcome => column![
                text("Welcome to dlpg!").size(50).align_x(Alignment::Center),
                text("Before you can start using dlpg we need to set up some stuff. \
                    Please don't close the window while this setup wizard is running \
                    otherwise you might upset it! (You don't want to upset a wizard do you?)"),
                row![
                    space().width(Length::Fill),
                    button("Next")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Next))
                ]
            ]
            .spacing(5)
            .width(Length::Fill),
            
            Step::DownloadConfirmation => column![
                text("Download shenanigance...").size(50).align_x(Alignment::Center),
                text("The mighty wizard needs to install additional data \
                    (yt-dlp from github releases). Do you allow it?"),
                row![
                    button("Quit")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Quit)),
                    space().width(Length::Fill),
                    button("Sure!")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Next))
                ]
            ].spacing(5).width(Length::Fill),
            
            Step::Download => {
                let progress = self.download_progress.blocking_lock();
                
                column![
                    text("Wizard at work").size(50).align_x(Alignment::Center),

                    text(progress.to_string()),
                    progress_bar(
                        0.0..=1.0,
                        progress.to_percentage()
                    ),
                ].spacing(5).width(Length::Fill)
            }

            Step::Test => column![
                text("Meow").size(50).align_x(Alignment::Center),

                text("Meow")
            ].spacing(5).width(Length::Fill),
            
            Step::Error(reason) => column![
                text("AAAAAAGH").size(50).align_x(Alignment::Center),
                text(format!("An error occured: {reason}")),
                row![
                    space().width(Length::Fill),
                    button("Quit")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Quit)),
                ]
            ].spacing(5).width(Length::Fill)
        })
        .padding(5)
        .style(|theme: &Theme| iced::widget::container::Style {
            background: Some(theme.extended_palette().background.stronger.color.into()),
            border: rounded(8),
            ..Default::default()
        });

        // Centering shit is still easier than css
        column![
            space().height(Length::Fill),
            row![
                space().width(Length::FillPortion(1)) ,
                ui.width(Length::FillPortion(4)),
                space().width(Length::FillPortion(1)) ,
            ],
            space().height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
    }
    
    fn update(&mut self, msg: Message) -> Task<crate::app::Message> {
        match msg {
            Message::OnboardingMsg(OnboardingMsg::Next) => {
                let next = self.step.next();
                match next {
                    Some(next) => {
                        let previous = self.step.clone();
                        
                        self.step = next;
                        if self.step == Step::Download && previous == Step::DownloadConfirmation {
                            return Task::done(Message::OnboardingMsg(OnboardingMsg::StartDownload));
                        }
                    }
                    None => panic!("Finished onboarding!")
                }
            },
            Message::OnboardingMsg(OnboardingMsg::SetToError(e)) => self.step = Step::Error(e),
            Message::OnboardingMsg(OnboardingMsg::Quit) => std::process::exit(0),
            Message::OnboardingMsg(OnboardingMsg::StartDownload) => {
                let os = if cfg!(target_os = "windows") {"win"} 
                    else if cfg!(target_os = "macos") {"macos"}
                    else if cfg!(target_os = "linux") {"linux"}
                    else {
                        self.step = Error("Operating system is not supported!".into()); 
                        return Task::none()
                    }
                ;
                let arch = match Arch::try_get_arch() {
                    Some(arch) => arch,
                    None => {
                        self.step = Error("System architecture is not supported!".into()); 
                        return Task::none()
                    }
                };
                let release_name = match arch.get_release_name(os) {
                    Ok(v) => v,
                    Err(e) => {
                        self.step = Error(e); 
                        return Task::none()
                    }
                };

                let dw_status = self.download_progress.clone();
                let datadir = self.datadir.clone();
                return Task::perform(
                    download_ytdlp(BASE_URL, release_name, datadir, dw_status.clone()),
                    |msg| Message::OnboardingMsg(msg)
                );
            }
            _ => panic!("Invalid message passed to Onboarding!")
        }
        
        Task::none()
    }
}

/// This function downloads, verifies and unpacks the ytdlp binary
async fn download_ytdlp(
    base_url: &str, 
    release_name: &str, 
    datadir: PathBuf, 
    dw_status: Arc<Mutex<DownloadProgress>>
) -> OnboardingMsg {
    let dw_size = {
        let royal_guard = dw_status.lock().await;
        if let DownloadProgress::Download(v) = &*royal_guard {v.clone()}
        else {panic!("Invalid download state passed to download ytdlp!")}
    };

    let zip_location = datadir.join("ytdlp.zip");
    
    let client = reqwest::Client::new();
    let mut chksums = Vec::<u8>::with_capacity(2000);
    let res = tokio::try_join!(
        handle_download(
            client.clone(), format!("{base_url}/yt-dlp_{release_name}.zip"), 
            OutputType::File(zip_location.clone()), dw_size.clone()
        ),
        handle_download(
            client, format!("{base_url}/{CHKSUM_NAME}"),
            OutputType::Memory(&mut chksums), dw_size
        )
    );

    if let Err(e) = res {
        return OnboardingMsg::SetToError(e)
    }

    {
        let mut guard = dw_status.lock().await;
        *guard = DownloadProgress::Checksum;
    }

    let zipfile = match OpenOptions::new()
        .read(true)
        .open(&zip_location){
            Ok(v) => v,
            Err(e) => return OnboardingMsg::SetToError(format!(
                "The wizard failed the glorius battle: FS error while opening zip. ({e})"
            ))
    };
    let filehash = match hash_reader::<Sha512, _>(zipfile) {
        Ok(v) => HEXLOWER.encode(&v),
        Err(e) => return OnboardingMsg::SetToError(format!(
            "The wizard failed the glorius battle: couldn't hash zip file. ({e})"
        ))
    };

    match find_and_compare_hashes(
        chksums, 
        filehash, 
        format!("yt-dlp_{release_name}.zip")
    ) {
        Ok(false) => return OnboardingMsg::SetToError("The wizard failed the glorius battle: hashes don't match!".into()),
        Err(e) => return OnboardingMsg::SetToError(e),
        Ok(true) => {
            {
                let mut guard = dw_status.lock().await;
                *guard = DownloadProgress::Unpacking;
            }
        }
    }

    // Unpack that shit
    // this lib won't allow just adding already opened file, so i 
    // guess we open the file for a 3rd time 
    let mut reader = match StreamingZipReader::open_with_buffer_size(
        &zip_location, 
        Some(128 * 1024)
    ) {
        Ok(v) => v,
        Err(e) => return OnboardingMsg::SetToError(format!("The wizard failed the glorius battle: failed to open zip archive! ({e})"))
    };
    reader.set_limits(ExtractLimits::strict());
    if let Err(e) = reader.extract_all(&datadir) {
        return OnboardingMsg::SetToError(format!("The wizard failed the glorius battle: failed to extract zip archive! ({e})"))
    }

    let _ = std::fs::remove_file(zip_location);

    #[cfg(target_family = "unix")]
    let postfix = "";
    
    #[cfg(target_family = "windows")]
    let postfix = ".exe";

    let bin_path = datadir.join(YTDLP_BINARY_NAME);
    if let Err(e) = std::fs::rename(
        datadir.join(format!("yt-dlp_{release_name}{postfix}")), 
        &bin_path
    ) {
        return OnboardingMsg::SetToError(format!("The wizard failed the glorius battle: failed to rename executable! ({e})"))
    }

    // On unix the executable bit has to be set 
    // (mode 700 will make it rwx for the user only)
    #[cfg(not(target_os = "windows"))]
    {
        let mut perm = std::fs::metadata(&bin_path).expect("Failed to read metadata of the file and I'm sick of making new matches").permissions();
        perm.set_mode(0o700);
        if let Err(e) = std::fs::set_permissions(bin_path, perm) {
            return OnboardingMsg::SetToError(format!("The wizard failed the glorius battle: failed to set permissions! ({e})"))
        }
    }
    // On windows you can run anything that has .exe at the end which sounds like a joke
    
    OnboardingMsg::Next
}

enum OutputType<'a> {
    File(PathBuf),
    Memory(&'a mut Vec<u8>)
}

/// Downloads the provided url to the provided path while updating 
/// the downloaded size to match how much we've downloaded
async fn handle_download(
    client: reqwest::Client, 
    url: String, 
    output: OutputType<'_>,
    downloaded_size: Arc<AtomicU64>
) -> Result<(), String> {
    let response = client
        .get(&url)
        .send()
        .await;

    // If let is used (instead of a match) to reduce nesting
    if let Err(e) = response {
        return Err(format!(
            "The wizard failed the glorius battle: failed to download yt-dlp. ({e})"
        ))
    }
    let response = response.unwrap();

    if !response.status().is_success() {
        // dbg!(&response);
        
        Err(format!(
            "The wizard failed the glorius battle: failed to download yt-dlp. (non 200 response code!)"
        ))?
    }
    
    // println!("Got response with code 200 for URL {url}");

    let mut body = response.bytes_stream();
    // A closure that defines how to insert bytes into the chosen output
    let mut inserter: Box<dyn FnMut(Bytes) -> Result<(), String> + Send> = match output {
        OutputType::File(path) => {
            // Open the file
            let file = match OpenOptions::new().write(true).create(true).open(path) {
                Ok(f) => Arc::new(f),
                Err(e) => return Err(format!(
                    "The wizard failed the glorius battle: failed to create temporary file. ({e})"
                ))
            };

            Box::new(move |bytes: Bytes| {
                let mut file = file.clone();
                match file.write(&bytes) {
                    Err(e) => Err(format!(
                        "The wizard failed the glorius battle: failed to download yt-dlp (FS write error). ({e})"
                    )),
                    Ok(size) => {
                        // Instead of retrying or something we use the secret weapon (hoping it never happens)
                        assert_eq!(size, bytes.len(), "Os refused to write all the bytes provided to it!");
                        Ok(())
                    }
                }
            })
        }
        OutputType::Memory(buff) => Box::new(|bytes: Bytes| {
            buff.append(&mut bytes.to_vec());
            Ok(())
        })
    };

    while let Some(byte) = body.next().await {
        match byte {
            Err(e) => return Err(format!(
                "The wizard failed the glorius battle: failed to download yt-dlp (transmission error). ({e})"
            )),
            Ok(bytes) => {
                downloaded_size.fetch_add(bytes.len() as u64, Ordering::SeqCst);
                inserter(bytes)?;
            }
        }
    }

    Ok(())
}

fn hash_reader<D: Digest, R: Read>(mut reader: R) -> anyhow::Result<Vec<u8>> {
    let mut hasher = D::new();
    let mut buffer = [0; 1024];

    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }

    Ok(hasher.finalize().to_vec())
}

/// Finds a hash in hashes based on the release name
fn find_and_compare_hashes(hashes: Vec<u8>, hash: String, release_name: String) -> Result<bool, String> {
    for line in hashes.split(|char| *char == b'\n') {
        if line.ends_with(release_name.as_bytes()) {
            return match line.split(|char| *char == b' ').next() {
                None => Err("The wizard failed the glorius battle: the provided hash file is invalid!".into()),
                Some(target) => Ok(target == hash.as_bytes())
            };
        }
    }
    
    Err("The wizard failed the glorius battle: couldn't find release in the provided hash file!".into())
}