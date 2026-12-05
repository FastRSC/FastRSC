package fastrsc.server.login;

/** What the login executor's lane takes one at a time, as upstream's one login thread does (LoginExecutor.java:57-74). */
sealed interface Laned permits ExecutorRequest, GenericRequest {}
