//! The notification centre of macOS.
//!
//! It takes notifications only from a program in its bundle (another one would be ended by an
//! exception), once the user has allowed them: macOS asks with the first one. A click brings
//! the program to the front, which macOS does itself; which notification it was is not told.

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
    UNUserNotificationCenter,
};

use super::{Clicked, Note};

pub struct Shown {
    in_bundle: bool,
}

impl Shown {
    pub fn new(_clicked: Clicked) -> Shown {
        let in_bundle = NSBundle::mainBundle().bundleIdentifier().is_some();
        if in_bundle {
            let answer = RcBlock::new(|_allowed: Bool, _error: *mut NSError| {});
            UNUserNotificationCenter::currentNotificationCenter()
                .requestAuthorizationWithOptions_completionHandler(
                    UNAuthorizationOptions::Alert,
                    &answer,
                );
        }
        Shown { in_bundle }
    }

    pub fn show(&mut self, note: Note) {
        if !self.in_bundle {
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&note.title));
        content.setBody(&NSString::from_str(&note.text));
        // the same name again takes the place of the one before
        let name = NSString::from_str(&format!("channel-{}", note.channel));
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&name, &content, None);
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    }

    pub fn clear(&mut self) {
        if self.in_bundle {
            UNUserNotificationCenter::currentNotificationCenter().removeAllDeliveredNotifications();
        }
    }
}
