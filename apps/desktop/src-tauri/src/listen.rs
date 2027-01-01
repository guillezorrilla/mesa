//! Hands-free's ears (ADR-0067): the microphone turned into text by macOS on this Mac, for one message
//! at a time. A Mac that cannot do that by itself is refused before anything is asked, so no sound
//! leaves it. It stops when the screen locks, whatever the page does.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{
    ns_string, NSDistributedNotificationCenter, NSError, NSNotification, NSOperationQueue, NSString,
};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};
use tauri::{AppHandle, Emitter};

/// The longest one listen lasts: the page asks again well before, so only one that is gone runs into it.
const LONGEST: Duration = Duration::from_secs(180);

/// Whether the screen is locked, as `watch_lock` hears it.
static LOCKED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What listens now, on the main thread, where all of it lives.
    static EARS: RefCell<Option<Ears>> = const { RefCell::new(None) };
}

struct Ears {
    id: u64,
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    _recognizer: Retained<SFSpeechRecognizer>,
}

impl Drop for Ears {
    fn drop(&mut self) {
        // SAFETY: on the main thread, where they were made; stopping twice does nothing.
        unsafe {
            self.engine.inputNode().removeTapOnBus(0);
            self.engine.stop();
            self.request.endAudio();
            self.task.cancel();
        }
    }
}

/// Listens until `listen_stop`: what was said so far comes as `listen://heard/<id>`, and
/// `listen://end/<id>` says why it ended by itself. Asks for the microphone the first time.
#[tauri::command]
pub async fn listen_start(app: AppHandle) -> Result<u64, String> {
    on_main(&app, |_| recognizer().map(|_| ())).await?;
    allowed().await?;
    let id = on_main(&app, begin).await?;
    let late = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(LONGEST).await;
        let _ = late.run_on_main_thread(move || stop(Some(id)));
    });
    Ok(id)
}

#[tauri::command]
pub fn listen_stop(app: AppHandle, id: u64) -> Result<(), String> {
    app.run_on_main_thread(move || stop(Some(id)))
        .map_err(|error| error.to_string())
}

/// Ends the listen `id`, or any.
fn stop(id: Option<u64>) {
    let ended = EARS.with_borrow_mut(|ears| ears.take_if(|ears| id.is_none_or(|id| id == ears.id)));
    // After the borrow, as ending it may call back.
    drop(ended);
}

/// The recognizer of the Mac's language, only when it runs on this Mac.
fn recognizer() -> Result<Retained<SFSpeechRecognizer>, String> {
    // SAFETY: plain calls of a framework that is there since macOS 10.15.
    let found = unsafe {
        SFSpeechRecognizer::init(<SFSpeechRecognizer as objc2::AnyThread>::alloc())
            .filter(|found| found.supportsOnDeviceRecognition())
    };
    found.ok_or_else(|| {
        "This Mac cannot turn speech in its language into text by itself, so hands-free is not \
         available. Turn on Dictation for the language in System Settings > Keyboard, then try again."
            .to_owned()
    })
}

/// Asks for speech recognition and the microphone; macOS shows each question once.
async fn allowed() -> Result<(), String> {
    for (what, heard) in [
        ("Speech Recognition", ask_speech as fn() -> _),
        ("Microphone", ask_microphone),
    ] {
        let answer = heard();
        let wait = tauri::async_runtime::spawn_blocking(move || answer.recv().unwrap_or(false));
        if !wait.await.unwrap_or(false) {
            return Err(refused(what));
        }
    }
    Ok(())
}

fn ask_speech() -> mpsc::Receiver<bool> {
    let (speech, heard) = mpsc::channel();
    let answer = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
        let _ = speech.send(status == SFSpeechRecognizerAuthorizationStatus::Authorized);
    });
    // SAFETY: the call copies the block, which may run on any thread: it only sends.
    unsafe { SFSpeechRecognizer::requestAuthorization(&answer) };
    heard
}

fn ask_microphone() -> mpsc::Receiver<bool> {
    let (microphone, heard) = mpsc::channel();
    let answer = RcBlock::new(move |granted: Bool| {
        let _ = microphone.send(granted.as_bool());
    });
    // SAFETY: as above; the media type is a constant of the framework. Without it nothing is sent,
    // which reads as no.
    unsafe {
        if let Some(audio) = AVMediaTypeAudio {
            AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &answer);
        }
    }
    heard
}

fn refused(what: &str) -> String {
    format!("Mesa may not use {what}. Allow it in System Settings > Privacy & Security > {what}.")
}

fn begin(app: &AppHandle) -> Result<u64, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    if LOCKED.load(Ordering::Relaxed) {
        return Err("The Mac is locked.".into());
    }
    stop(None);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let recognizer = recognizer()?;
    // SAFETY: on the main thread. The tap only appends to the request, which takes buffers from any
    // thread, and the results come on the main queue, the recognizer's default.
    let ears = unsafe {
        let request = SFSpeechAudioBufferRecognitionRequest::new();
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(true);
        request.setAddsPunctuation(true);
        let engine = AVAudioEngine::new();
        let input = engine.inputNode();
        let format = input.outputFormatForBus(0);
        // With no microphone the tap would raise an exception.
        if format.sampleRate() <= 0.0 || format.channelCount() == 0 {
            return Err("No microphone is connected.".into());
        }
        let sink = request.clone();
        let tap = RcBlock::new(
            move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
                sink.appendAudioPCMBuffer(buffer.as_ref());
            },
        );
        input.installTapOnBus_bufferSize_format_block(
            0,
            1024,
            Some(&format),
            RcBlock::as_ptr(&tap),
        );
        engine.prepare();
        if let Err(error) = engine.startAndReturnError() {
            input.removeTapOnBus(0);
            return Err(format!(
                "The microphone did not start: {}",
                error.localizedDescription()
            ));
        }
        let task = recognizer.recognitionTaskWithRequest_resultHandler(&request, &results(app, id));
        Ears {
            id,
            engine,
            request,
            task,
            _recognizer: recognizer,
        }
    };
    EARS.set(Some(ears));
    Ok(id)
}

type Results = RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>;

/// Passes on what was said, and the end of a listen that was not stopped.
fn results(app: &AppHandle, id: u64) -> Results {
    let app = app.clone();
    let before = RefCell::new(String::new());
    RcBlock::new(
        move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            // SAFETY: each is null or alive for the call.
            let (result, error) = unsafe { (result.as_ref(), error.as_ref()) };
            let mut last = error.is_some();
            if let Some(result) = result {
                // SAFETY: plain reads.
                let (text, pause) = unsafe {
                    last |= result.isFinal();
                    let text = result.bestTranscription().formattedString().to_string();
                    (text, result.speechRecognitionMetadata().is_some())
                };
                let text = whole(&before.borrow(), &text);
                if pause {
                    before.replace(text.clone());
                }
                let _ = app.emit(&format!("listen://heard/{id}"), text);
            }
            if last {
                let why = error.map(|error| error.localizedDescription().to_string());
                let _ = app.emit(&format!("listen://end/{id}"), why);
                // From another thread, so after this call: the block belongs to what it drops.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = app.run_on_main_thread(move || stop(Some(id)));
                });
            }
        },
    )
}

/// All that was said: after a pause some versions of macOS start the text again, others go on with it,
/// with its punctuation and capitals as they then fit.
fn whole(before: &str, text: &str) -> String {
    match words(text).starts_with(&words(before)) {
        true => text.to_owned(),
        false => format!("{before} {text}"),
    }
}

fn words(text: &str) -> Vec<String> {
    let bare = |word: &str| {
        word.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let all = text
        .split_whitespace()
        .map(|word| bare(word).to_lowercase());
    all.filter(|word| !word.is_empty()).collect()
}

/// From the start of the app, a locked screen ends any listen and lets none begin, and the page is told.
pub fn watch_lock(app: &AppHandle) {
    let app = app.clone();
    on_notice(ns_string!("com.apple.screenIsLocked"), move || {
        LOCKED.store(true, Ordering::Relaxed);
        stop(None);
        let _ = app.emit("mac://locked", ());
    });
    on_notice(ns_string!("com.apple.screenIsUnlocked"), || {
        LOCKED.store(false, Ordering::Relaxed);
    });
}

/// Does `heard` on the main queue at each `name` macOS posts, for as long as the app runs.
fn on_notice(name: &NSString, heard: impl Fn() + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| heard());
    // SAFETY: the observer is never removed, and the block runs on the main queue.
    unsafe {
        let observer = NSDistributedNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            );
        std::mem::forget(observer);
    }
}

/// What `task` gives on the main thread.
async fn on_main<T: Send + 'static>(
    app: &AppHandle,
    task: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (done, waits) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = done.send(task(&handle));
    })
    .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || waits.recv())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn what_was_said_before_a_pause_stays_once() {
        assert_eq!(whole("", "Read the tide"), "Read the tide");
        assert_eq!(
            whole("Read the tide", "Read the tide table"),
            "Read the tide table"
        );
        assert_eq!(
            whole("Read the tide.", "And the wind"),
            "Read the tide. And the wind"
        );
        assert_eq!(
            whole("Read the tide.", "Read the tide and the wind."),
            "Read the tide and the wind."
        );
    }
}
