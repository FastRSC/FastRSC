plugins {
    id("openrsc.oss")
}

dependencies {
    api(project(":client-render"))
    api(project(":game-data"))
    api(project(":nav"))
    api(libs.jackson.databind)
    api(libs.slf4j.api)
    runtimeOnly(libs.logback.classic)
    testImplementation(libs.junit.jupiter)
}

// NpcPortraitsTest checks the viewer's portrait table against the NPCs the atlas bakes.
tasks.test {
    inputs.file("../viewer/src/npc-portraits.json")
        .withPropertyName("npcPortraits").withPathSensitivity(PathSensitivity.RELATIVE)
}

// ClientDefinitionsTest checks client-render's copy of the client's definitions against the client's own.
tasks.test {
    inputs.file("../client-render/src/main/java/com/openrsc/client/entityhandling/EntityHandler.java")
        .withPropertyName("clientDefinitionsCopy").withPathSensitivity(PathSensitivity.RELATIVE)
}
