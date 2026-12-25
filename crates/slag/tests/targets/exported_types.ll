target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%class.matrix.float.2.3 = type { [2 x <3 x float>] }
%class.matrix.float.2.2 = type { [2 x <2 x float>] }
%class.matrix.bool.2.2 = type { [2 x <2 x i1>] }
%class.matrix.float.3.2 = type { [3 x <2 x float>] }
%struct.Base = type { i32 }
%struct.Inner = type { i32, <3 x float> }
%struct.Outer = type { %struct.Base, [3 x <2 x i32>], %struct.Inner, %class.matrix.float.2.3, %class.matrix.float.2.3, half }
%struct.Pair = type { float, float }

; Function Attrs: nounwind readnone
declare float @dx.op.tertiary.f32(i32, float, float, float) #3

; Function Attrs: nounwind
define void @"\01?nothing@@YAXXZ"() #0 {
  ret void
}

; Function Attrs: nounwind
define i1 @"\01?flags@@YA_N_NV?$vector@_N$02@@AIA_NAIAV?$vector@_N$01@@@Z"(i1 zeroext %0, <3 x i1> %1, i32* noalias nocapture dereferenceable(4) %2, <2 x i32>* noalias nocapture dereferenceable(8) %3) #1 {
  %5 = alloca i32, align 4
  %6 = alloca [2 x i32], align 4
  %7 = extractelement <3 x i1> %1, i32 0
  %8 = extractelement <3 x i1> %1, i32 1
  %9 = extractelement <3 x i1> %1, i32 2
  %10 = load i32, i32* %2, align 4
  %11 = icmp ne i32 %10, 0
  %12 = zext i1 %11 to i32
  store i32 %12, i32* %5, align 4
  %13 = getelementptr [2 x i32], [2 x i32]* %6, i32 0, i32 0
  %14 = zext i1 %9 to i32
  store i32 %14, i32* %13, align 4
  %15 = getelementptr [2 x i32], [2 x i32]* %6, i32 0, i32 1
  %16 = zext i1 %7 to i32
  store i32 %16, i32* %15, align 4
  %17 = load i32, i32* %5, align 4
  %18 = icmp ne i32 %17, 0
  %19 = xor i1 %18, true
  %20 = zext i1 %19 to i32
  store i32 %20, i32* %5, align 4
  br i1 %0, label %21, label %22

; <label>:21                                      ; preds = %4
  br label %22

; <label>:22                                      ; preds = %21, %4
  %23 = phi i1 [ false, %4 ], [ %8, %21 ]
  %24 = load i32, i32* %5, align 4
  %25 = icmp ne i32 %24, 0
  %26 = zext i1 %25 to i32
  store i32 %26, i32* %2, align 4
  %27 = getelementptr [2 x i32], [2 x i32]* %6, i32 0, i32 0
  %28 = load i32, i32* %27, align 4
  %29 = icmp ne i32 %28, 0
  %30 = getelementptr [2 x i32], [2 x i32]* %6, i32 0, i32 1
  %31 = load i32, i32* %30, align 4
  %32 = icmp ne i32 %31, 0
  %33 = zext i1 %29 to i32
  %34 = zext i1 %32 to i32
  %35 = insertelement <2 x i32> zeroinitializer, i32 %33, i32 0
  %36 = insertelement <2 x i32> %35, i32 %34, i32 1
  store <2 x i32> %36, <2 x i32>* %3, align 4
  ret i1 %23
}

; Function Attrs: nounwind
define half @"\01?little@@YA$f16@$f16@V?$vector@$f16@$02@@FV?$vector@G$01@@AIAG@Z"(half %0, <3 x half> %1, i16 signext %2, <2 x i16> %3, i16* noalias nocapture dereferenceable(2) %4) #2 {
  %6 = alloca i16, align 2
  %7 = extractelement <3 x half> %1, i32 0
  %8 = extractelement <2 x i16> %3, i32 0
  %9 = extractelement <2 x i16> %3, i32 1
  %10 = load i16, i16* %4, align 2
  store i16 %10, i16* %6, align 2
  %11 = load i16, i16* %6, align 2
  %12 = add i16 %11, %9
  store i16 %12, i16* %6, align 2
  %13 = fadd fast half %0, %7
  %14 = sitofp i16 %2 to half
  %15 = fadd fast half %13, %14
  %16 = uitofp i16 %8 to half
  %17 = fadd fast half %15, %16
  %18 = load i16, i16* %6, align 2
  store i16 %18, i16* %4, align 2
  ret half %17
}

; Function Attrs: nounwind
define double @"\01?large@@YANN_JV?$vector@_K$01@@@Z"(double %0, i64 %1, <2 x i64> %2) #0 {
  %4 = extractelement <2 x i64> %2, i32 1
  %5 = sitofp i64 %1 to double
  %6 = fadd fast double %0, %5
  %7 = uitofp i64 %4 to double
  %8 = fadd fast double %6, %7
  ret double %8
}

; Function Attrs: nounwind
define %class.matrix.float.3.2 @"\01?product@@YA?AV?$matrix@M$02$01@@V?$matrix@M$01$02@@V?$matrix@M$01$01@@V?$matrix@_N$01$01@@@Z"(%class.matrix.float.2.3 %0, %class.matrix.float.2.2 %1, %class.matrix.bool.2.2 %2) #0 {
  %4 = alloca <6 x float>, align 4
  %5 = alloca <4 x float>, align 4
  %6 = alloca <4 x i1>, align 1
  %7 = alloca <6 x float>, align 4
  %8 = bitcast <6 x float>* %4 to %class.matrix.float.2.3*
  store %class.matrix.float.2.3 %0, %class.matrix.float.2.3* %8, align 4
  %9 = load <6 x float>, <6 x float>* %4, align 4
  %10 = extractelement <6 x float> %9, i32 0
  %11 = extractelement <6 x float> %9, i32 1
  %12 = extractelement <6 x float> %9, i32 2
  %13 = extractelement <6 x float> %9, i32 3
  %14 = extractelement <6 x float> %9, i32 4
  %15 = extractelement <6 x float> %9, i32 5
  %16 = bitcast <4 x float>* %5 to %class.matrix.float.2.2*
  store %class.matrix.float.2.2 %1, %class.matrix.float.2.2* %16, align 4
  %17 = load <4 x float>, <4 x float>* %5, align 4
  %18 = extractelement <4 x float> %17, i32 0
  %19 = extractelement <4 x float> %17, i32 1
  %20 = extractelement <4 x float> %17, i32 2
  %21 = extractelement <4 x float> %17, i32 3
  %22 = bitcast <4 x i1>* %6 to %class.matrix.bool.2.2*
  store %class.matrix.bool.2.2 %2, %class.matrix.bool.2.2* %22, align 4
  %23 = load <4 x i1>, <4 x i1>* %6, align 4
  %24 = extractelement <4 x i1> %23, i32 2
  br i1 %24, label %25, label %38

; <label>:25                                      ; preds = %3
  %26 = fmul fast float %10, %18
  %27 = call float @dx.op.tertiary.f32(i32 46, float %13, float %20, float %26)  ; FMad(a,b,c)
  %28 = fmul fast float %10, %19
  %29 = call float @dx.op.tertiary.f32(i32 46, float %13, float %21, float %28)  ; FMad(a,b,c)
  %30 = fmul fast float %11, %18
  %31 = call float @dx.op.tertiary.f32(i32 46, float %14, float %20, float %30)  ; FMad(a,b,c)
  %32 = fmul fast float %11, %19
  %33 = call float @dx.op.tertiary.f32(i32 46, float %14, float %21, float %32)  ; FMad(a,b,c)
  %34 = fmul fast float %12, %18
  %35 = call float @dx.op.tertiary.f32(i32 46, float %15, float %20, float %34)  ; FMad(a,b,c)
  %36 = fmul fast float %12, %19
  %37 = call float @dx.op.tertiary.f32(i32 46, float %15, float %21, float %36)  ; FMad(a,b,c)
  br label %39

; <label>:38                                      ; preds = %3
  br label %39

; <label>:39                                      ; preds = %38, %25
  %40 = phi float [ %27, %25 ], [ %10, %38 ]
  %41 = phi float [ %29, %25 ], [ %13, %38 ]
  %42 = phi float [ %31, %25 ], [ %11, %38 ]
  %43 = phi float [ %33, %25 ], [ %14, %38 ]
  %44 = phi float [ %35, %25 ], [ %12, %38 ]
  %45 = phi float [ %37, %25 ], [ %15, %38 ]
  %46 = insertelement <6 x float> zeroinitializer, float %40, i32 0
  %47 = insertelement <6 x float> %46, float %41, i32 1
  %48 = insertelement <6 x float> %47, float %42, i32 2
  %49 = insertelement <6 x float> %48, float %43, i32 3
  %50 = insertelement <6 x float> %49, float %44, i32 4
  %51 = insertelement <6 x float> %50, float %45, i32 5
  %52 = bitcast <6 x float>* %7 to %class.matrix.float.3.2*
  store <6 x float> %51, <6 x float>* %7, align 4
  %53 = load %class.matrix.float.3.2, %class.matrix.float.3.2* %52, align 4
  ret %class.matrix.float.3.2 %53
}

; Function Attrs: nounwind
define void @"\01?change@@YA?AUOuter@@U1@U1@UInner@@@Z"(%struct.Outer* noalias nocapture sret %0, %struct.Outer* nocapture readonly %1, %struct.Outer* noalias nocapture %2, %struct.Inner* noalias nocapture %3) #4 {
  %5 = alloca [6 x i32], align 4
  %6 = alloca [3 x float], align 4
  %7 = alloca [6 x float], align 4
  %8 = alloca [6 x float], align 4
  %9 = alloca half, align 2
  %10 = alloca [3 x float], align 4
  %11 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 0, i32 0
  %12 = load i32, i32* %11, align 4
  %13 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 1, i32 0
  %14 = load <2 x i32>, <2 x i32>* %13, align 4
  %15 = extractelement <2 x i32> %14, i32 0
  %16 = extractelement <2 x i32> %14, i32 1
  %17 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 1, i32 2
  %18 = load <2 x i32>, <2 x i32>* %17, align 4
  %19 = extractelement <2 x i32> %18, i32 0
  %20 = extractelement <2 x i32> %18, i32 1
  %21 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 2, i32 0
  %22 = load i32, i32* %21, align 4
  %23 = icmp ne i32 %22, 0
  %24 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 2, i32 1
  %25 = load <3 x float>, <3 x float>* %24, align 4
  %26 = extractelement <3 x float> %25, i32 0
  %27 = extractelement <3 x float> %25, i32 1
  %28 = extractelement <3 x float> %25, i32 2
  %29 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 3
  %30 = bitcast %class.matrix.float.2.3* %29 to <6 x float>*
  %31 = load <6 x float>, <6 x float>* %30, align 4
  %32 = extractelement <6 x float> %31, i32 0
  %33 = extractelement <6 x float> %31, i32 1
  %34 = extractelement <6 x float> %31, i32 2
  %35 = extractelement <6 x float> %31, i32 3
  %36 = extractelement <6 x float> %31, i32 4
  %37 = extractelement <6 x float> %31, i32 5
  %38 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 4
  %39 = bitcast %class.matrix.float.2.3* %38 to <6 x float>*
  %40 = load <6 x float>, <6 x float>* %39, align 4
  %41 = extractelement <6 x float> %40, i32 0
  %42 = extractelement <6 x float> %40, i32 1
  %43 = extractelement <6 x float> %40, i32 2
  %44 = extractelement <6 x float> %40, i32 3
  %45 = extractelement <6 x float> %40, i32 4
  %46 = extractelement <6 x float> %40, i32 5
  %47 = getelementptr %struct.Outer, %struct.Outer* %1, i32 0, i32 5
  %48 = load half, half* %47, align 2
  %49 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 0, i32 0
  %50 = load i32, i32* %49, align 4
  %51 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 1, i32 0
  %52 = load <2 x i32>, <2 x i32>* %51, align 4
  %53 = extractelement <2 x i32> %52, i32 0
  %54 = extractelement <2 x i32> %52, i32 1
  %55 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 1, i32 1
  %56 = load <2 x i32>, <2 x i32>* %55, align 4
  %57 = extractelement <2 x i32> %56, i32 0
  %58 = extractelement <2 x i32> %56, i32 1
  %59 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 1, i32 2
  %60 = load <2 x i32>, <2 x i32>* %59, align 4
  %61 = extractelement <2 x i32> %60, i32 0
  %62 = extractelement <2 x i32> %60, i32 1
  %63 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 2, i32 0
  %64 = load i32, i32* %63, align 4
  %65 = icmp ne i32 %64, 0
  %66 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 2, i32 1
  %67 = load <3 x float>, <3 x float>* %66, align 4
  %68 = extractelement <3 x float> %67, i32 0
  %69 = extractelement <3 x float> %67, i32 1
  %70 = extractelement <3 x float> %67, i32 2
  %71 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 3
  %72 = bitcast %class.matrix.float.2.3* %71 to <6 x float>*
  %73 = load <6 x float>, <6 x float>* %72, align 4
  %74 = extractelement <6 x float> %73, i32 0
  %75 = extractelement <6 x float> %73, i32 1
  %76 = extractelement <6 x float> %73, i32 2
  %77 = extractelement <6 x float> %73, i32 3
  %78 = extractelement <6 x float> %73, i32 4
  %79 = extractelement <6 x float> %73, i32 5
  %80 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 4
  %81 = bitcast %class.matrix.float.2.3* %80 to <6 x float>*
  %82 = load <6 x float>, <6 x float>* %81, align 4
  %83 = extractelement <6 x float> %82, i32 0
  %84 = extractelement <6 x float> %82, i32 1
  %85 = extractelement <6 x float> %82, i32 2
  %86 = extractelement <6 x float> %82, i32 3
  %87 = extractelement <6 x float> %82, i32 4
  %88 = extractelement <6 x float> %82, i32 5
  %89 = getelementptr %struct.Outer, %struct.Outer* %2, i32 0, i32 5
  %90 = load half, half* %89, align 2
  %91 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 0
  store i32 %53, i32* %91, align 4
  %92 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 1
  store i32 %54, i32* %92, align 4
  %93 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 2
  store i32 %57, i32* %93, align 4
  %94 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 3
  store i32 %58, i32* %94, align 4
  %95 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 4
  store i32 %61, i32* %95, align 4
  %96 = getelementptr [6 x i32], [6 x i32]* %5, i32 0, i32 5
  store i32 %62, i32* %96, align 4
  %97 = zext i1 %65 to i32
  %98 = getelementptr [3 x float], [3 x float]* %6, i32 0, i32 0
  store float %68, float* %98, align 4
  %99 = getelementptr [3 x float], [3 x float]* %6, i32 0, i32 1
  store float %69, float* %99, align 4
  %100 = getelementptr [3 x float], [3 x float]* %6, i32 0, i32 2
  store float %70, float* %100, align 4
  %101 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 0
  store float %74, float* %101, align 4
  %102 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 1
  store float %75, float* %102, align 4
  %103 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 2
  store float %76, float* %103, align 4
  %104 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 3
  store float %77, float* %104, align 4
  %105 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 4
  store float %78, float* %105, align 4
  %106 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 5
  store float %79, float* %106, align 4
  %107 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 0
  store float %83, float* %107, align 4
  %108 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 1
  store float %84, float* %108, align 4
  %109 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 2
  store float %85, float* %109, align 4
  %110 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 3
  store float %86, float* %110, align 4
  %111 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 4
  store float %87, float* %111, align 4
  %112 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 5
  store float %88, float* %112, align 4
  store half %90, half* %9, align 2
  %113 = zext i1 %23 to i32
  %114 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 0
  store float %26, float* %114, align 4
  %115 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 1
  store float %27, float* %115, align 4
  %116 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 2
  store float %28, float* %116, align 4
  %117 = load half, half* %9, align 2
  %118 = fadd fast half %117, %48
  store half %118, half* %9, align 2
  store float %41, float* %104, align 4
  store float %42, float* %105, align 4
  store float %43, float* %106, align 4
  %119 = load i32, i32* %95, align 4
  %120 = load i32, i32* %96, align 4
  %121 = load i32, i32* %91, align 4
  %122 = load i32, i32* %92, align 4
  %123 = load i32, i32* %93, align 4
  %124 = load i32, i32* %94, align 4
  %125 = load i32, i32* %95, align 4
  %126 = load i32, i32* %96, align 4
  %127 = icmp ne i32 %97, 0
  %128 = load float, float* %98, align 4
  %129 = load float, float* %99, align 4
  %130 = load float, float* %100, align 4
  %131 = load float, float* %101, align 4
  %132 = load float, float* %102, align 4
  %133 = load float, float* %103, align 4
  %134 = load float, float* %104, align 4
  %135 = load float, float* %105, align 4
  %136 = load float, float* %106, align 4
  %137 = load float, float* %107, align 4
  %138 = load float, float* %108, align 4
  %139 = load float, float* %109, align 4
  %140 = load float, float* %110, align 4
  %141 = load float, float* %111, align 4
  %142 = load float, float* %112, align 4
  %143 = load half, half* %9, align 2
  store i32 %50, i32* %49, align 4
  %144 = insertelement <2 x i32> zeroinitializer, i32 %121, i32 0
  %145 = insertelement <2 x i32> %144, i32 %122, i32 1
  store <2 x i32> %145, <2 x i32>* %51, align 4
  %146 = insertelement <2 x i32> zeroinitializer, i32 %123, i32 0
  %147 = insertelement <2 x i32> %146, i32 %124, i32 1
  store <2 x i32> %147, <2 x i32>* %55, align 4
  %148 = insertelement <2 x i32> zeroinitializer, i32 %125, i32 0
  %149 = insertelement <2 x i32> %148, i32 %126, i32 1
  store <2 x i32> %149, <2 x i32>* %59, align 4
  %150 = zext i1 %127 to i32
  store i32 %150, i32* %63, align 4
  %151 = insertelement <3 x float> zeroinitializer, float %128, i32 0
  %152 = insertelement <3 x float> %151, float %129, i32 1
  %153 = insertelement <3 x float> %152, float %130, i32 2
  store <3 x float> %153, <3 x float>* %66, align 4
  %154 = insertelement <6 x float> zeroinitializer, float %131, i32 0
  %155 = insertelement <6 x float> %154, float %132, i32 1
  %156 = insertelement <6 x float> %155, float %133, i32 2
  %157 = insertelement <6 x float> %156, float %134, i32 3
  %158 = insertelement <6 x float> %157, float %135, i32 4
  %159 = insertelement <6 x float> %158, float %136, i32 5
  store <6 x float> %159, <6 x float>* %72, align 4
  %160 = insertelement <6 x float> zeroinitializer, float %137, i32 0
  %161 = insertelement <6 x float> %160, float %138, i32 1
  %162 = insertelement <6 x float> %161, float %139, i32 2
  %163 = insertelement <6 x float> %162, float %140, i32 3
  %164 = insertelement <6 x float> %163, float %141, i32 4
  %165 = insertelement <6 x float> %164, float %142, i32 5
  store <6 x float> %165, <6 x float>* %81, align 4
  store half %143, half* %89, align 2
  %166 = icmp ne i32 %113, 0
  %167 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 0
  %168 = load float, float* %167, align 4
  %169 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 1
  %170 = load float, float* %169, align 4
  %171 = getelementptr [3 x float], [3 x float]* %10, i32 0, i32 2
  %172 = load float, float* %171, align 4
  %173 = getelementptr %struct.Inner, %struct.Inner* %3, i32 0, i32 0
  %174 = zext i1 %166 to i32
  store i32 %174, i32* %173, align 4
  %175 = getelementptr %struct.Inner, %struct.Inner* %3, i32 0, i32 1
  %176 = insertelement <3 x float> zeroinitializer, float %168, i32 0
  %177 = insertelement <3 x float> %176, float %170, i32 1
  %178 = insertelement <3 x float> %177, float %172, i32 2
  store <3 x float> %178, <3 x float>* %175, align 4
  %179 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 0, i32 0
  store i32 %12, i32* %179, align 4
  %180 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 1, i32 0
  %181 = insertelement <2 x i32> zeroinitializer, i32 %15, i32 0
  %182 = insertelement <2 x i32> %181, i32 %16, i32 1
  store <2 x i32> %182, <2 x i32>* %180, align 4
  %183 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 1, i32 1
  %184 = insertelement <2 x i32> zeroinitializer, i32 %119, i32 0
  %185 = insertelement <2 x i32> %184, i32 %120, i32 1
  store <2 x i32> %185, <2 x i32>* %183, align 4
  %186 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 1, i32 2
  %187 = insertelement <2 x i32> zeroinitializer, i32 %19, i32 0
  %188 = insertelement <2 x i32> %187, i32 %20, i32 1
  store <2 x i32> %188, <2 x i32>* %186, align 4
  %189 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 2, i32 0
  %190 = zext i1 %23 to i32
  store i32 %190, i32* %189, align 4
  %191 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 2, i32 1
  %192 = insertelement <3 x float> zeroinitializer, float %26, i32 0
  %193 = insertelement <3 x float> %192, float %27, i32 1
  %194 = insertelement <3 x float> %193, float %28, i32 2
  store <3 x float> %194, <3 x float>* %191, align 4
  %195 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 3
  %196 = bitcast %class.matrix.float.2.3* %195 to <6 x float>*
  %197 = insertelement <6 x float> zeroinitializer, float %32, i32 0
  %198 = insertelement <6 x float> %197, float %33, i32 1
  %199 = insertelement <6 x float> %198, float %34, i32 2
  %200 = insertelement <6 x float> %199, float %35, i32 3
  %201 = insertelement <6 x float> %200, float %36, i32 4
  %202 = insertelement <6 x float> %201, float %37, i32 5
  store <6 x float> %202, <6 x float>* %196, align 4
  %203 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 4
  %204 = bitcast %class.matrix.float.2.3* %203 to <6 x float>*
  %205 = insertelement <6 x float> zeroinitializer, float %41, i32 0
  %206 = insertelement <6 x float> %205, float %42, i32 1
  %207 = insertelement <6 x float> %206, float %43, i32 2
  %208 = insertelement <6 x float> %207, float %44, i32 3
  %209 = insertelement <6 x float> %208, float %45, i32 4
  %210 = insertelement <6 x float> %209, float %46, i32 5
  store <6 x float> %210, <6 x float>* %204, align 4
  %211 = getelementptr %struct.Outer, %struct.Outer* %0, i32 0, i32 5
  store half %48, half* %211, align 2
  ret void
}

; Function Attrs: nounwind
define void @"\01?lists@@YA$$BY03HY03HY01$$CAV?$vector@M$01@@H@Z"([4 x i32]* noalias nocapture sret %0, [4 x i32]* nocapture readonly %1, [2 x <2 x float>]* noalias nocapture %2, i32 %3) #5 {
  %5 = alloca [4 x float], align 4
  %6 = alloca [4 x i32], align 4
  %7 = getelementptr [4 x i32], [4 x i32]* %1, i32 0, i32 0
  %8 = load i32, i32* %7, align 4
  %9 = getelementptr [4 x i32], [4 x i32]* %1, i32 0, i32 1
  %10 = load i32, i32* %9, align 4
  %11 = getelementptr [4 x i32], [4 x i32]* %1, i32 0, i32 2
  %12 = load i32, i32* %11, align 4
  %13 = getelementptr [4 x i32], [4 x i32]* %1, i32 0, i32 3
  %14 = load i32, i32* %13, align 4
  %15 = getelementptr [2 x <2 x float>], [2 x <2 x float>]* %2, i32 0, i32 0
  %16 = load <2 x float>, <2 x float>* %15, align 4
  %17 = extractelement <2 x float> %16, i32 0
  %18 = extractelement <2 x float> %16, i32 1
  %19 = getelementptr [2 x <2 x float>], [2 x <2 x float>]* %2, i32 0, i32 1
  %20 = load <2 x float>, <2 x float>* %19, align 4
  %21 = extractelement <2 x float> %20, i32 0
  %22 = extractelement <2 x float> %20, i32 1
  %23 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 0
  store float %17, float* %23, align 4
  %24 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 1
  store float %18, float* %24, align 4
  %25 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 2
  store float %21, float* %25, align 4
  %26 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 3
  store float %22, float* %26, align 4
  %27 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 0
  store i32 %8, i32* %27, align 4
  %28 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 1
  store i32 %10, i32* %28, align 4
  %29 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 2
  store i32 %12, i32* %29, align 4
  %30 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 3
  store i32 %14, i32* %30, align 4
  %31 = sub i32 1, %3
  %32 = mul i32 %31, 2
  %33 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 %32
  %34 = load float, float* %33, align 4
  %35 = add i32 %32, 1
  %36 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 %35
  %37 = load float, float* %36, align 4
  %38 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 %3
  %39 = load i32, i32* %38, align 4
  %40 = sitofp i32 %39 to float
  %41 = fadd fast float %34, %40
  %42 = fadd fast float %37, %40
  %43 = mul i32 %3, 2
  %44 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 %43
  store float %41, float* %44, align 4
  %45 = add i32 %43, 1
  %46 = getelementptr [4 x float], [4 x float]* %5, i32 0, i32 %45
  store float %42, float* %46, align 4
  %47 = add i32 %3, 1
  %48 = load float, float* %24, align 4
  %49 = fptosi float %48 to i32
  %50 = getelementptr [4 x i32], [4 x i32]* %6, i32 0, i32 %47
  store i32 %49, i32* %50, align 4
  %51 = load i32, i32* %27, align 4
  %52 = load i32, i32* %28, align 4
  %53 = load i32, i32* %29, align 4
  %54 = load i32, i32* %30, align 4
  %55 = load float, float* %23, align 4
  %56 = load float, float* %24, align 4
  %57 = load float, float* %25, align 4
  %58 = load float, float* %26, align 4
  %59 = insertelement <2 x float> zeroinitializer, float %55, i32 0
  %60 = insertelement <2 x float> %59, float %56, i32 1
  store <2 x float> %60, <2 x float>* %15, align 4
  %61 = insertelement <2 x float> zeroinitializer, float %57, i32 0
  %62 = insertelement <2 x float> %61, float %58, i32 1
  store <2 x float> %62, <2 x float>* %19, align 4
  %63 = getelementptr [4 x i32], [4 x i32]* %0, i32 0, i32 0
  store i32 %51, i32* %63, align 4
  %64 = getelementptr [4 x i32], [4 x i32]* %0, i32 0, i32 1
  store i32 %52, i32* %64, align 4
  %65 = getelementptr [4 x i32], [4 x i32]* %0, i32 0, i32 2
  store i32 %53, i32* %65, align 4
  %66 = getelementptr [4 x i32], [4 x i32]* %0, i32 0, i32 3
  store i32 %54, i32* %66, align 4
  ret void
}

; Function Attrs: nounwind
define float @"\01?few@@YAMHUPair@@MH@Z"(i32 %0, %struct.Pair* nocapture readonly %1, float %2, i32 %3) #6 {
  %5 = getelementptr %struct.Pair, %struct.Pair* %1, i32 0, i32 0
  %6 = load float, float* %5, align 4
  %7 = getelementptr %struct.Pair, %struct.Pair* %1, i32 0, i32 1
  %8 = load float, float* %7, align 4
  %9 = icmp eq i32 %0, 1
  br i1 %9, label %10, label %12

; <label>:10                                      ; preds = %4
  %11 = fsub fast float %6, %8
  br label %15

; <label>:12                                      ; preds = %4
  %13 = sitofp i32 %3 to float
  %14 = fadd fast float %2, %13
  br label %15

; <label>:15                                      ; preds = %12, %10
  %16 = phi float [ %11, %10 ], [ %14, %12 ]
  ret float %16
}

; Function Attrs: nounwind
define i32 @"\01?deep_inside_0@@YAHH@Z"(i32 %0) #0 {
  %2 = add i32 %0, 1
  ret i32 %2
}

; Function Attrs: nounwind
define i32 @"\01?pick@@YAHH@Z"(i32 %0) #0 {
  %2 = mul i32 %0, 2
  ret i32 %2
}

; Function Attrs: nounwind
define float @"\01?pick@@YAMM@Z"(float %0) #0 {
  %2 = fmul fast float %0, 3.000000e+00
  ret float %2
}

; Function Attrs: nounwind
define float @"\01?pick@@YAMV?$vector@M$01@@0AIAM@Z"(<2 x float> %0, <2 x float> %1, float* noalias nocapture dereferenceable(4) %2) #7 {
  %4 = alloca float, align 4
  %5 = extractelement <2 x float> %0, i32 0
  %6 = extractelement <2 x float> %1, i32 1
  %7 = load float, float* %2, align 4
  store float %7, float* %4, align 4
  %8 = load float, float* %4, align 4
  %9 = fadd fast float %8, 1.000000e+00
  store float %9, float* %4, align 4
  %10 = fadd fast float %5, %6
  %11 = load float, float* %4, align 4
  store float %11, float* %2, align 4
  ret float %10
}

attributes #0 = { nounwind }
attributes #1 = { nounwind }
attributes #2 = { nounwind }
attributes #3 = { nounwind readnone }
attributes #4 = { nounwind }
attributes #5 = { nounwind }
attributes #6 = { nounwind }
attributes #7 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, !"", null, null, !5}
!5 = !{i32 0, i64 9437284}
