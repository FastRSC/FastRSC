//! The walker the bots walk with (`bot_walker::Walk`): linked in for the hosted build (`native`), or the walker's
//! WebAssembly module in a sandbox for the self-hosted one (`wasm`). The engine itself knows only the trait.

pub use bot_walker::*;

#[cfg(feature = "native-walker")]
pub mod native;
#[cfg(feature = "wasm-walker")]
pub mod wasm;

/// A test's walker of `input`'s map: the walker linked in where the build has it, else the walker's module that
/// `FASTRSC_WALK_WASM` names (Gradle's walker module, `wasm::Module::of_test`); a build with neither has none.
#[cfg(test)]
pub fn of_input(input: bot_inputs::Input) -> Box<dyn Walk> {
    #[cfg(feature = "native-walker")]
    {
        let world: &'static walk::World = Box::leak(Box::new(walk::World::load(input, 16)));
        Box::new(native::Native::new(world))
    }
    #[cfg(all(not(feature = "native-walker"), feature = "wasm-walker"))]
    {
        Box::new(wasm::Wasm::of_input(wasm::Module::of_test(), &input.write()).expect("the module's world"))
    }
    #[cfg(not(any(feature = "native-walker", feature = "wasm-walker")))]
    {
        drop(input);
        panic!("a test's realm walks: build the tests with native-walker or wasm-walker")
    }
}
