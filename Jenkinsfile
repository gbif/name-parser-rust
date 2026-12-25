// CI/CD for gbif/name-parser-rust — the Java FFM binding (bindings/java), deployed to GBIF Nexus.
// Modelled on the CatalogueOfLife/backend Jenkinsfile (same shared library, tools, Maven settings
// config, and release flow), with one addition: the Java JAR bundles the nameparser-ffi Rust
// cdylib, so we `cargo build` it before the Maven build. The Rust engine + the Python/R/CLI
// artifacts publish to their own channels (crates.io / PyPI / CRAN / GitHub Releases), not here —
// see DISTRIBUTION.md.
//
// NOTE: ci/build-cdylib.sh bootstraps Rust and the cross-compilers, so a plain Linux agent with curl
// (and ideally python3) builds the native libraries of all five platforms (DISTRIBUTION.md §3).

@Library('gbif-common-jenkins-pipelines') _

pipeline {
  agent any
  tools {
    maven 'Maven 3.9.9'
    jdk 'LibericaJDK25'
  }
  options {
    disableConcurrentBuilds()
    buildDiscarder(logRotator(numToKeepStr: '10'))
    skipDefaultCheckout(true)   // disables auto checkout - we wipe the workspace here
    skipStagesAfterUnstable()
    timestamps()
  }
  parameters {
    separator(name: "release_separator", sectionHeader: "Release Parameters")
    booleanParam(name: 'RELEASE', defaultValue: false, description: 'Do a Maven release of the Java FFM binding (bindings/java)')
    string(name: 'RELEASE_VERSION', defaultValue: '', description: 'Release version (optional)')
    string(name: 'DEVELOPMENT_VERSION', defaultValue: '', description: 'Development version (optional)')
  }
  stages {
    stage('Checkout') {
      steps {
        deleteDir()             // clean workspace
        checkout scm            // fresh clone
      }
    }

    // The Java FFM binding bundles the nameparser-ffi cdylib into its JAR (bindings/java/pom.xml
    // copies target/release/libnameparser_ffi.* into native/${os.detected.classifier}/), so build
    // the release cdylib first. The script bootstraps rustup if the agent has no Rust, so this
    // runs on a plain `agent any`. Only for the snapshot deploy below: nothing uses the libraries on
    // another branch, and the release stage builds its own from the checkout it releases.
    stage('Build native cdylib') {
      when {
        allOf {
          not { expression { params.RELEASE } };
          branch 'main';
        }
      }
      steps {
        sh 'bash ci/build-cdylib.sh'
      }
    }

    stage('Maven build') {
      // Snapshot deploy is main-only: every push to main auto-deploys X-SNAPSHOT to Nexus. PRs and
      // feature branches are tested by GitHub Actions (.github/workflows/ci.yml), not deployed here,
      // so they never overwrite the shared -SNAPSHOT.
      when {
        allOf {
          not { expression { params.RELEASE } };
          branch 'main';
        }
      }
      steps {
        withMaven(
          globalMavenSettingsConfig: 'org.jenkinsci.plugins.configfiles.maven.GlobalMavenSettingsConfig1387378707709',
          mavenOpts: '-Xmx2048m -Dorg.slf4j.simpleLogger.showDateTime=true -Dorg.slf4j.simpleLogger.dateTimeFormat=HH:mm:ss,SSS',
          mavenSettingsConfig: 'b043019e-79d8-48fd-8ecf-b20e3fb0a3cc',
          traceability: true
        ) {
          sh '''mvn -f bindings/java/pom.xml clean -U deploy'''
        }
      }
    }

    // Maven release of the single native-binding module. Two things make release:perform work here:
    // (1) the <scm> block in bindings/java/pom.xml (release:prepare tags via SCM); (2) the classifier
    // JARs read their cdylibs from ${native.staging.dir} (a pom property) -- release:perform builds
    // in a fresh target/checkout where nothing is staged, so -Darguments below points that inner
    // build at the cdylibs build-cdylib.sh already staged in the OUTER $WORKSPACE, rather than
    // rebuilding them inside the checkout. (The snapshot deploy in 'Maven build' above stays the
    // every-commit flow.) A first release should be run as a dry-run to confirm end to end.
    stage('Maven release: Java FFM binding') {
      when {
        allOf {
          expression { params.RELEASE };
          branch 'main';
        }
      }
      steps {
        script {
          def releaseArgs = utils.createReleaseArgs(params.RELEASE_VERSION, params.DEVELOPMENT_VERSION, false)
          configFileProvider(
            [configFile(fileId: 'org.jenkinsci.plugins.configfiles.maven.GlobalMavenSettingsConfig1387378707709',
              variable: 'MAVEN_SETTINGS_XML')]) {
            // Re-checkout ON the branch (not the detached HEAD from `checkout scm`) so
            // maven-release-plugin can commit + push the version bumps. The `git` step defaults to
            // branch `master`; this repo's default branch is `main`, so name it explicitly (else:
            // "Couldn't find any revision to build" on origin/master).
            git branch: 'main', url: 'https://github.com/gbif/name-parser-rust.git'
            sh 'bash ci/build-cdylib.sh --all'   // all five classifier JARs, or no release
            sh "mvn -s \$MAVEN_SETTINGS_XML -f bindings/java/pom.xml -B -Denforcer.skip=true -Darguments=\"-DskipTests -DskipITs -Dnative.staging.dir=\$WORKSPACE/bindings/java/native-staging\" release:prepare release:perform -Dtag=v${params.RELEASE_VERSION} ${releaseArgs}"
          }
        }
      }
    }
  }

  post {
    success {
      echo 'Pipeline executed successfully!'
    }
    failure {
      echo 'Pipeline execution failed!'
    }
  }
}
