# Desktop development guide

## The stack

React and TypeScript render the interface in a desktop web view. Tauri creates the application window and connects the interface to Rust. Rust can access operating system resources and run audio processing without blocking the interface.

The interface calls Rust through Tauri commands. Rust can emit events when capture status changes or a transcript is ready.

## macOS integration

The menu bar icon and its menu let SpeakTrace run without an open window. Microphone access requires macOS permission and an explanation of why the app needs it. A native macOS API can identify the foreground application. This does not reliably identify the conversation partner.

The app should stop capture immediately when paused. Sleep and wake, microphone changes and permission revocation need explicit handling.

## Build tools

Development requires Node.js and a package manager, Rust with Cargo, and Apple's Xcode development tools. Tauri's macOS build requirements should be checked when setting up the project. Xcode provides the SDK and signing tools used to produce a Mac app bundle.

A local development build can run on the developer's Mac. Sharing a polished build generally involves signing and notarization with Apple.

## Learning milestones

As each milestone lands, document what changed, where the main files live, and how to observe the behavior. Keep the focus on the parts a TypeScript developer needs to understand when debugging.
