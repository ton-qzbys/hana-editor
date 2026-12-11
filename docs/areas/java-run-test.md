# L4 Java, Gradle, Run, Test

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
JDK discovery (PATH, JAVA_HOME, `~/.jdks`, `~/.gradle/jdks`, Program Files vendors, scoop, SDKMAN), toolchain from `build.gradle(.kts)`, one Java for helper/Run/Gradle/terminal, status chip + card incl. outside-terminal check; services from `settings.gradle` and opened folders, profiles from `application-*.properties` (+ `.env.<profile>`), several at once; Run/Stop via `gradlew bootRun`; tests via `gradlew test --tests`, JUnit XML, gutter icons, Test tab, expected vs actual, rerun failed. Debug = v2. Commands: `java_overview`, `set_project_java`, `list_services`, `run_service`, `stop_service`, `run_log`, `run_tests`, `test_results`, `rerun_failed`; events `run_output`, `test_result`. The status bar Java chip shows `ProjectInfo.java` today.
