// MIT-licensed (LICENSE in this directory), unlike the rest of this repository.
plugins {
    id("openrsc.oss")
}

dependencies {
    compileOnly(libs.jetbrains.annotations)
    implementation(libs.zstd.jni)
    testImplementation(libs.junit.jupiter)
}
