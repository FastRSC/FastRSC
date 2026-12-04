// The build's own helpers (TestInputs and its plugin), in Java against the Gradle API: nothing to resolve.
plugins {
    java
}

dependencies {
    implementation(gradleApi())
}
