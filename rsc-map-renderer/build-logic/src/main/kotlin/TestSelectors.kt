// A surefire-style test selector (FooTest, Bar*IT, FooIT#method, FooIT#a+b, a.b.FooTest) as Gradle test filter
// patterns, one per method it names.
fun surefireSelectorToPatterns(selector: String): List<String> {
    val (cls, methods) = selector.split('#', limit = 2).let { it[0] to it.getOrNull(1) }
    val qualified = if ('.' in cls) cls else "*.$cls"
    val named = methods?.split('+')?.map { it.trim() }?.filter { it.isNotEmpty() }.orEmpty()
    return if (named.isEmpty()) listOf(qualified) else named.map { "$qualified.$it" }
}

// A comma-separated list of selectors, as -Dtest takes them; empty for null.
fun surefireSelectors(value: String?): List<String> =
    value?.split(',')?.map { it.trim() }?.filter { it.isNotEmpty() }?.flatMap(::surefireSelectorToPatterns)
        ?: emptyList()
