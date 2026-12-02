// Every test task of the build under JaCoCo's agent on fastrsc's classes (the harness's left out), each to its own
// <fcov.out>/<project>-<task>.exec: -Pfcov.agent=<jacocoagent.jar> -Pfcov.out=<dir>. Without them it changes nothing.
// A task's test JVMs (-Pfastrsc.testForks) all write its one .exec, each appending its own session under the agent's
// file lock: append=false would leave only the last JVM's. The caller empties <fcov.out> first.
// The tasks always run, neither up to date nor from the build cache, since a task that does not run writes no .exec.
val fcovAgent = gradle.startParameter.projectProperties["fcov.agent"]
val fcovOut = gradle.startParameter.projectProperties["fcov.out"]
if (fcovAgent != null && fcovOut != null) {
    allprojects {
        val projectName = name
        tasks.withType<Test>().configureEach {
            jvmArgs("-javaagent:$fcovAgent=destfile=$fcovOut/$projectName-$name.exec,includes=fastrsc.*," +
                "excludes=fastrsc.harness.*,inclnolocationclasses=true,append=true")
            outputs.upToDateWhen { false }
            outputs.cacheIf { false }
        }
    }
}
