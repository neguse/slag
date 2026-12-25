target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }

@corner = internal unnamed_addr constant [9 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 5.000000e+00, float 6.000000e+00, float 7.000000e+00, float 9.000000e+00, float 1.000000e+01, float 1.100000e+01], align 4
@row = internal unnamed_addr constant [3 x float] [float 5.000000e+00, float 6.000000e+00, float 7.000000e+00], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @fill() {
  %1 = alloca [3 x float], align 4
  %2 = alloca [4 x float], align 4
  %3 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 0
  store float 6.000000e+00, float* %3, align 4
  %4 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 1
  store float 4.000000e+00, float* %4, align 4
  %5 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 2
  store float 4.000000e+00, float* %5, align 4
  %6 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 0
  store float 2.000000e+00, float* %6, align 4
  %7 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 1
  store float 0.000000e+00, float* %7, align 4
  %8 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 2
  store float 2.000000e+00, float* %8, align 4
  %9 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 3
  store float 2.000000e+00, float* %9, align 4
  %10 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %11 = alloca [6 x float], align 4
  %12 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 0
  store float 0.000000e+00, float* %12, align 4
  %13 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 1
  store float 1.000000e+00, float* %13, align 4
  %14 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 2
  store float 4.000000e+00, float* %14, align 4
  %15 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 3
  store float 9.000000e+00, float* %15, align 4
  %16 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 4
  store float -1.000000e+00, float* %16, align 4
  %17 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 5
  store float 2.500000e+01, float* %17, align 4
  %18 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %19 = urem i32 %18, 3
  %20 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 %19
  %21 = load float, float* %20, align 4
  %22 = mul i32 %19, 3
  %23 = add i32 %22, 2
  %24 = getelementptr [9 x float], [9 x float]* @corner, i32 0, i32 %23
  %25 = load float, float* %24, align 4
  %26 = fadd fast float %21, %25
  store float %26, float* %20, align 4
  %27 = mul i32 4, %18
  %28 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 1
  %29 = load float, float* %28, align 4
  %30 = and i32 %18, 1
  %31 = mul i32 %30, 2
  %32 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 %31
  %33 = load float, float* %32, align 4
  %34 = fadd fast float %29, %33
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %27, i32 0, float %34, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %35 = add i32 %27, 1
  %36 = getelementptr [3 x float], [3 x float]* @row, i32 0, i32 %19
  %37 = load float, float* %36, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %35, i32 0, float %37, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %38 = add i32 %27, 2
  %39 = urem i32 %18, 6
  %40 = getelementptr [6 x float], [6 x float]* %11, i32 0, i32 %39
  %41 = load float, float* %40, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %38, i32 0, float %41, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %42 = add i32 %27, 3
  %43 = sitofp i32 5 to float
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %42, i32 0, float %43, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"o", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{void ()* @fill, !"fill", null, !4, !9}
!9 = !{i32 0, i64 16, i32 4, !10}
!10 = !{i32 1, i32 1, i32 1}
