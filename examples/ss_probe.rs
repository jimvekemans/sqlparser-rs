use sqlparser::dialect::SingleStoreDialect;
use sqlparser::parser::Parser;
fn main() {
    for sql in std::env::args().skip(1) {
        match Parser::parse_sql(&SingleStoreDialect {}, &sql) {
            Ok(s) => println!("OK   {sql}\n     -> {}\n     {:?}", s[0], s[0]),
            Err(e) => println!("FAIL {sql}\n     {e}"),
        }
    }
}
