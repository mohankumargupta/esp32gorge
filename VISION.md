# ESP32Gorge

## 1. Project vision

ESP32Gorge is a configuration-driven firmware generation tool for ESP32 microcontrollers.

It is inspired by [ESPHome](https://esphome.io/), particularly its approach to describing hardware, connecting sensors and devices, validating configurations, and generating runnable firmware.

However, ESP32Gorge has a fundamentally different implementation philosophy.

Rather than targeting PlatformIO, Arduino, or ESP-IDF as its primary development environment, ESP32Gorge targets the modern Rust embedded ecosystem.

The primary target is:

- `no_std` Rust.
- `esp-hal` as the hardware abstraction layer.
- `embedded-hal` 1.0 and `embedded-hal-async` 1.0 for driver interoperability.
- Embassy for asynchronous execution and embedded application development.
- The broader Rust embedded ecosystem, particularly reusable crates available through crates.io.

The objective is to make embedded firmware development more declarative without sacrificing the flexibility, type safety, and control offered by Rust.

## 2. Why the name ESP32Gorge?

The project was originally conceived as ESPForge and implemented in Rust. That project was published on crates.io.

However, the Blood programming language subsequently provided an opportunity to reconsider the architecture and build the system from first principles.

The project was therefore renamed ESP32Gorge to align with the Blood naming theme.

This is an opportunity to avoid simply evolving the original implementation and instead reconsider the fundamental architecture, abstractions, and compilation pipeline.

## 3. Purpose

ESP32Gorge is intended to be a CLI tool that:

1. Accepts a declarative description of an ESP32-based hardware project.
2. Describes the microcontroller and its connected peripherals, sensors, and devices.
3. Validates the hardware configuration and checks compatibility.
4. Resolves hardware resources, component dependencies, and driver requirements.
5. Generates a Rust project containing the necessary firmware infrastructure.
6. Allows the developer to write application logic in ordinary Rust.
7. Compiles into runnable firmware for the selected ESP32 microcontroller.

The intended developer experience should be similar to ESPHome CLI:

Describe the hardware, implement the application logic, generate the project, build it, and flash the firmware.

## 4. Configuration language: ESPF

Instead of YAML, ESP32Gorge uses a custom configuration language called ESPF.

Configuration files use the `.espf.txt` extension.

ESPF describes the hardware configuration and the relationships between hardware components.

It is deliberately declarative.

**ESPF must not contain executable application code.**

Application logic belongs in ordinary Rust source files, particularly:

`src/app.rs`

This separation is intentional:

- ESPF describes what hardware exists and how it is configured.
- Rust describes what the application does.
- ESP32Gorge connects the two through validation, resolution, and code generation.

The configuration language should be explicit, readable, and suitable for static validation.

## 5. Application code

Application code lives alongside the ESPF configuration.

For example:

```text
my-project/
├── project.espf.txt
└── src/
    └── app.rs
```

The application should interact with logical devices and components rather than directly manipulating physical peripherals.

For example, application code should interact with an LED component rather than directly acquiring and configuring a GPIO peripheral.

If an application needs functionality that is not represented by an existing component, the appropriate solution should be to introduce a reusable component abstraction rather than bypass the architecture.

This establishes a clear separation between:

- Physical hardware resources.
- Logical hardware components.
- Device drivers.
- Application behaviour.

## 6. Driver ecosystem

ESP32Gorge should leverage the existing Rust embedded driver ecosystem rather than maintaining its own collection of sensor and device drivers.

The intention is to reuse crates.io packages wherever practical.

Drivers must satisfy the following requirements:

- Support `no_std`.
- Preferably implement `embedded-hal-async` 1.0.
- At minimum implement `embedded-hal` 1.0.
- Be compatible with the selected ESP32 hardware abstraction layer.

ESP32Gorge should provide a mechanism for integrating these drivers into its component system.

Possible approaches include:

- Native Rust integration shims.
- Component manifests describing driver requirements and configuration.
- Generated adapter code.
- A combination of these approaches.

One of the central architectural questions for this rewrite is determining which integration mechanism provides the best balance of simplicity, type safety, maintainability, and extensibility.

Do not assume that ESP32Gorge needs to own or reimplement the underlying driver code.

## 7. Generated Rust project

Apart from the ESPF file format, the only other firm 
decision that has been made is how rust no_std code
generation will occur.

ESP32Gorge generates a standalone Rust project
using the esp-generate CLI tool.

the general usage looks like this:

esp-generate --headless -o esp32c3 -o unstable-hal -o log -o esp-backtrace minimal

esp-generate.toml
-----------------


### Profiles

```toml
[profiles]
default = [
    "wifi",
    "unstable-hal",
    "embassy",
    "alloc",
    "log",
    "esp-backtrace",
    "espflash",
]

minimal = [
    "unstable-hal",
    "log",
    "esp-backtrace",
    "espflash",
]
```

Profiles provide convenient collections of commonly used configuration options.

### Available features

```toml
[features]
available = [
    "wifi",
    "ble-trouble",
    "unstable-hal",
    "embassy",
    "alloc",
    "log",
    "defmt",
    "esp-backtrace",
    "panic-rtt-target",
    "probe-rs",
    "espflash",
    "embedded-test",
    "stack-smashing-protection",
]
```

Features control optional capabilities and dependencies in the generated Rust project.

### Supported chips

```toml
[chips]
available = [
    "esp32",
    "esp32c2",
    "esp32c3",
    "esp32c5",
    "esp32c6",
    "esp32c61",
    "esp32h2",
    "esp32p4",
    "esp32s2",
    "esp32s3",
    "esp32s31",
]
```


### Generated files

```toml
[generated]
include = [
    "rust-toolchain.toml",
    "Cargo.toml",
    "build.rs",
    ".cargo/config.toml",
    ".cargo/esp-config.toml",
]
```

i then override the src directory with my own.
the design of which(eg. if templating library to be used)
is to still to be determined.

## 8. Architectural principles

The rewrite should follow these principles:

1. **First principles:** Derive abstractions from the actual hardware, software, and developer requirements rather than copying existing frameworks.
2. **Explicit over implicit:** Hardware resources, dependencies, configuration, and relationships should be understandable and inspectable.
3. **Type safety:** Use Rust's type system wherever possible to catch invalid configurations and incompatible components.
4. **Separation of concerns:** Keep hardware description, hardware resolution, driver integration, application logic, and code generation distinct.
5. **Reuse:** Prefer existing Rust embedded crates over reinventing drivers and infrastructure.
6. **`no_std` first:** Do not make `std` or ESP-IDF assumptions part of the primary architecture.
7. **Extensibility:** Make it possible to add chips, peripherals, components, and drivers without rewriting the core.
8. **Validation before generation:** Detect invalid hardware configurations and incompatible dependencies before emitting firmware code.

## 9. Engineering objectives

The purpose of this rewrite is not simply to reproduce the functionality of the original ESPForge project.

It is to establish a sound architecture for a new generation of configuration-driven embedded firmware development.

Investigate and establish:

- The appropriate ESPF language model.
- The component and device catalogue.
- Hardware capability modelling.
- Hardware resource allocation and conflict detection.
- Driver integration and dependency resolution.
- The boundary between configuration and Rust application code.
- The intermediate representations required by the compiler.
- The firmware generation strategy.
- The build and flashing workflow.

Avoid introducing abstractions without a demonstrated need.

Where multiple architectural approaches are possible, explain their trade-offs and recommend the simplest design that satisfies the requirements.

## 10. How to approach this project

Act as a senior embedded Rust architect and compiler engineer.

Approach the design incrementally and critically.

Do not blindly accept existing ESPForge architecture, ESPHome implementation details, or conventional embedded framework designs.

Use ESPHome as a reference for developer experience and configuration-driven hardware modelling, not as an architectural blueprint.

Use the Rust embedded ecosystem as the foundation for implementation.

Distinguish clearly between:

- Established project requirements.
- Proposed architectural decisions.
- Unresolved design questions.
- Implementation details.

Do not prematurely generate large amounts of code.

First establish a coherent architecture, justify its abstractions, and demonstrate how the design works with realistic examples.

The ultimate goal is a maintainable, type-safe, extensible system that makes developing ESP32 firmware with Rust significantly more approachable.
